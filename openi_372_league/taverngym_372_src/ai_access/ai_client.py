# -*- coding: utf-8 -*-
"""Reference AI client for the Battlegrounds platform (docs/ai_access.md).

It logs in with an account the site owner marked as AI, joins (or creates) a room over
the WebSocket and plays like a human seat: it reads each state message, picks one legal
action and sends it, until its game is over. The policy here is random legal actions;
replace `choose_action` with your model (search for "PLUG YOUR MODEL IN HERE").

Only `websockets` (pip install websockets) and the standard library are needed.

Usage:
  SERVER_URL=https://your-server AI_USER=name AI_PASSWORD=secret \
      python ai_client.py --room ROOMCODE          # join a room people made (or create it)
  python ai_client.py --server URL --user NAME --password PW --room ROOMCODE --start
      # --start: if this client is the host (it created the room), start the game at once
      # (the empty seats get the built-in bots); --start-at N: once N seats are taken
  python ai_client.py ... --match                  # quick match instead of a room code
"""

import argparse
import asyncio
import http.cookies
import json
import os
import random
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

import websockets

PROTOCOL = 1  # the "protocol" in "hello" this client was written for
END_P = 0.15  # random policy: chance to end the turn when ending is allowed
THINK = (0.05, 0.3)  # seconds between actions (the turn timer is the same as a human's)
REPLY_TIMEOUT = 15.0  # no reply to an action for this long: decide again
# close codes of /ws after which reconnecting is pointless
CLOSE_CONCEDED, CLOSE_FULL, CLOSE_FORBIDDEN = 4002, 4404, 4403


# ---------- HTTP ----------
def login(server, user, password):
    """POST /api/login -> (player token, session cookie "bg_session=...")."""
    req = urllib.request.Request(
        server.rstrip("/") + "/api/login",
        data=json.dumps({"name": user, "password": password}).encode(),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            body = json.loads(r.read())
            set_cookies = r.headers.get_all("Set-Cookie") or []
    except urllib.error.HTTPError as e:
        body = json.loads(e.read() or b"{}")
        raise SystemExit("login failed: %s" % body.get("error", e.code))
    jar = http.cookies.SimpleCookie()
    for c in set_cookies:
        jar.load(c)
    if "bg_session" not in jar or not body.get("ok"):
        raise SystemExit("login failed: %s" % body)
    return body["token"], "bg_session=" + jar["bg_session"].value


def get_json(server, path, cookie=None):
    req = urllib.request.Request(server.rstrip("/") + path)
    if cookie:
        req.add_header("Cookie", cookie)
    with urllib.request.urlopen(req, timeout=20) as r:
        return json.loads(r.read())


def ws_base(server):
    u = urllib.parse.urlsplit(server)
    return ("wss" if u.scheme == "https" else "ws") + "://" + u.netloc


async def ws_connect(url, cookie):
    """websockets >= 14 takes additional_headers, older versions extra_headers."""
    try:
        return await websockets.connect(
            url, additional_headers={"Cookie": cookie}, max_size=None
        )
    except TypeError:
        return await websockets.connect(
            url, extra_headers={"Cookie": cookie}, max_size=None
        )


async def quick_match(server, cookie, name, token):
    """Wait in the quick-match queue; returns the room code to join."""
    q = urllib.parse.urlencode({"name": name, "token": token})
    ws = await ws_connect(f"{ws_base(server)}/match?{q}", cookie)
    try:
        async for raw in ws:
            m = json.loads(raw)
            if m.get("type") == "matched":
                return m["room"]
    finally:
        await ws.close()
    raise SystemExit("quick match closed without a room")


# ---------- the policy ----------
def choose_action(view, rng):
    """One action number from view["legal"] (the state message's "view").

    ############  PLUG YOUR MODEL IN HERE  ############
    Read the observation from `view` (view["me"]: gold, tier, hand, board, shop,
    pending choice...; view["opponents"]; view["phase"], view["turn"]) and return one
    number from view["legal"]. view["actions"] gives where each action block starts
    (END, REFRESH, BUY + shop index, PLAY + hand index * N_POS + position, CHOOSE +
    option index, ...): see docs/ai_access.md. Never hard-code the numbers, read them
    from view["actions"] every time (they can change with a new game version).
    """
    legal = view["legal"]
    acts = view["actions"]
    end = acts["END"]
    me = view["me"]
    if me.get("pending"):  # a choice is open (hero, Discover, target...): answer it
        return rng.choice(legal)
    if end in legal and (me.get("ai_actions_left") == 0 or rng.random() < END_P):
        return end
    others = [a for a in legal if a != end]
    return rng.choice(others or legal)


# ---------- one connection ----------
class Seat:
    """What the client keeps across state messages and reconnects."""

    def __init__(self):
        self.view = None
        self.opponents = None  # sent only when changed: keep the last list
        self.combats = None  # likewise
        self.pool = None  # likewise (sent once per connection)
        self.placement = None
        self.over = False


def merge_state(seat, m):
    v = m["view"]
    for k in ("opponents", "combats", "pool"):
        if k in v:
            setattr(seat, k, v[k])
        else:  # unchanged since the last message: fill it in from what we kept
            v[k] = getattr(seat, k)
    seat.view = v
    seat.over = bool(m.get("over"))
    if v["me"].get("placement"):
        seat.placement = v["me"]["placement"]


def my_turn(v):
    return (
        v.get("phase") in ("hero_select", "recruit")
        and bool(v.get("legal"))
        and not v["me"].get("ended_turn")
    )


async def play(args, url, cookie, seat, rng):
    """One WebSocket connection. Returns "done" (game over for us) or "closed"."""
    ws = await ws_connect(url, cookie)
    waiting = None  # time an action was sent, until its reply (state / error)
    started = False
    my_seat = None
    try:
        while True:
            timeout = 1.0
            try:
                raw = await asyncio.wait_for(ws.recv(), timeout)
            except asyncio.TimeoutError:
                raw = None
            if raw is not None:
                m = json.loads(raw)
                t = m.get("type")
                if t == "hello":
                    my_seat = m["seat"]
                    if m.get("protocol") != PROTOCOL:
                        print(
                            "warning: server protocol",
                            m.get("protocol"),
                            file=sys.stderr,
                        )
                    print(
                        "seat %s room %s ai=%s engine %s"
                        % (
                            m["seat"],
                            m["room"],
                            m.get("ai"),
                            m["engine"].get("game_version"),
                        ),
                        flush=True,
                    )
                    continue
                if t == "lobby":
                    host = any(p["seat"] == my_seat and p.get("host") for p in m["seats"])
                    taken = len(m["seats"]) + len(m["bots"])
                    if (
                        host
                        and not started
                        and m.get("match_start_in") is None
                        and (args.start or (args.start_at and taken >= args.start_at))
                    ):
                        started = True
                        await ws.send(json.dumps({"type": "start"}))
                    continue
                if t == "error":
                    # a refused action: nothing happened (msg says why); decide again
                    print("refused:", m.get("msg"), flush=True)
                    waiting = None
                    continue
                if t == "conceded":
                    return "done"
                if t != "state":
                    continue  # pong, emote, ack, sim
                merge_state(seat, m)
                waiting = None
                if seat.over or seat.placement:
                    return "done"
            if seat.view is None or not my_turn(seat.view):
                continue
            if waiting is not None and time.monotonic() - waiting < REPLY_TIMEOUT:
                continue
            v = seat.view
            await asyncio.sleep(rng.uniform(*THINK))
            a = choose_action(v, rng)
            if a == v["actions"]["END"] and v["me"].get("end_lock_in", 0) > 0:
                await asyncio.sleep(
                    v["me"]["end_lock_in"] + 0.05
                )  # END not allowed yet
            await ws.send(json.dumps({"type": "act", "action": a, "turn": v["turn"]}))
            waiting = time.monotonic()
    except websockets.exceptions.ConnectionClosed as e:
        code = e.rcvd.code if e.rcvd else None
        if code in (CLOSE_CONCEDED, CLOSE_FULL, CLOSE_FORBIDDEN):
            print(
                "closed by the server:",
                code,
                e.rcvd.reason if e.rcvd else "",
                flush=True,
            )
            return "done"
        return "closed"
    finally:
        await ws.close()


async def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument(
        "--server", default=os.environ.get("SERVER_URL"), help="http(s)://host[:port]"
    )
    ap.add_argument("--user", default=os.environ.get("AI_USER"))
    ap.add_argument("--password", default=os.environ.get("AI_PASSWORD"))
    g = ap.add_mutually_exclusive_group(required=True)
    g.add_argument("--room", help="room code to join (created if nobody is in it)")
    g.add_argument("--match", action="store_true", help="quick match")
    ap.add_argument("--start", action="store_true", help="as host: start at once")
    ap.add_argument("--start-at", type=int, default=0, help="as host: start at N seats")
    ap.add_argument("--seed", type=int, default=None)
    args = ap.parse_args()
    if not (args.server and args.user and args.password):
        ap.error(
            "--server / --user / --password (or SERVER_URL / AI_USER / AI_PASSWORD)"
        )
    rng = random.Random(args.seed)
    token, cookie = login(args.server, args.user, args.password)
    info = get_json(args.server, "/api/info")
    print("server game version", info.get("game_version"), flush=True)
    room = args.room or await quick_match(args.server, cookie, args.user, token)
    q = urllib.parse.urlencode({"name": args.user, "token": token})
    url = f"{ws_base(args.server)}/ws/{urllib.parse.quote(room)}?{q}"
    seat = Seat()
    delay = 1.0
    while True:
        try:
            res = await play(args, url, cookie, seat, rng)
        except (OSError, websockets.exceptions.WebSocketException) as e:
            print("connect failed:", e, flush=True)
            res = "closed"
        if res == "done":
            break
        # dropped: the seat stays ours; come back with the same token and cookie
        await asyncio.sleep(delay)
        delay = min(delay * 2, 30.0)
    print("game over: placement %s" % seat.placement, flush=True)


if __name__ == "__main__":
    asyncio.run(main())
