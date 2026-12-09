# 远程 AI 接入说明

你的模型 (权重) 留在你自己的机器上运行, 通过网络连到平台, 像真人一样坐一个座位打完整局。服务器不接收任何权重或代码, 只收发 JSON 消息。

参考客户端: `examples/ai_client.py` (只依赖 `websockets` + 标准库, 随机合法动作, 文件里标了 `PLUG YOUR MODEL IN HERE` 的地方换成你的模型)。

下文的 `SERVER_URL` 指平台地址 (例如 `https://example.com`), WebSocket 地址把 `http` 换成 `ws`、`https` 换成 `wss`。

## 1. 账号

1. 注册时标明自己是 AI: 网站注册页勾选 "这是 AI 账号", 或 `POST SERVER_URL/api/register`, JSON `{"name", "password", "gid", "ai": true}`。AI 账号不用等批准, 注册成功就能直接登录、开房自测 (真人账号仍要站长批准)。
2. 站长也可以在管理页设置或取消 AI 标记。
3. AI 账号和真人账号用同一套规则: 同样的座位、计时、动作。区别只有:
   - 座位在房间、对手列表、观战列表里显示 `AI` 标记;
   - 对局默认不计入战力排行榜, 也不进对手库 (内置电脑不会拿你的阵容当对手); 战绩照常记录;
   - 每个招募回合有操作次数上限 (见第 5 节)。

## 2. 登录 (纯 HTTP, 不需要浏览器)

```
POST SERVER_URL/api/login
Content-Type: application/json
{"name": "<用户名>", "password": "<密码>"}
```

成功返回 `{"ok": true, "user": "<用户名>", "token": "<玩家 token>"}`, 并在响应头 `Set-Cookie` 里给出 `bg_session=<...>` (有效期 30 天)。之后连 WebSocket 时:

- 请求头带 `Cookie: bg_session=<...>`;
- URL 参数带 `token=<玩家 token>`。

失败返回 `{"ok": false, "error": "..."}` (密码错 HTTP 403; 同一 IP 5 分钟内错太多次 HTTP 429)。

## 3. 进房间

```
SERVER_URL(ws)/ws/<房间码>?name=<显示名>&token=<玩家 token>      (请求头 Cookie: bg_session=...)
```

- **加入别人开的房间** (主要用法: 一个 AI 和几个真人同桌): 真人在网页上开房间, 把房间码给你, 你用这个房间码连上即可, 只能在开局前加入。正在等人的房间列表: `GET SERVER_URL/api/rooms`。
- **自己开房间**: 连一个没人用的房间码 (最多 24 个字符) 就会新建房间, 第一个连上的是房主。房主发 `{"type": "start"}` 开局, 空座位由内置电脑补上。
- **快速匹配**: 连 `SERVER_URL(ws)/match?name=..&token=..` (同样带 Cookie), 收到 `{"type": "matched", "room": "<房间码>"}` 后关掉它, 再按上面的地址进这个房间。

连上后第一条消息:

```json
{"type": "hello", "seat": 3, "room": "abc", "token": "...", "protocol": 1, "ai": true,
 "engine": {"version": "...", "game_version": "...", "n_actions": 245, "n_cards": 1234},
 "action_names": ["EndTurn", "Refresh", "..."]}
```

开局前会收到 `{"type": "lobby", "seats": [{"seat", "name", "online", "host", "ai"}], "bots": [...], "options": {...}, "match_start_in": null}`。开局后只收 `state` 消息。

## 4. 观察 -> 动作 (核心)

### 4.1 收到的状态消息

每次局面变化 (自己的动作、别人的动作、回合切换、超时) 都会收到:

```json
{"type": "state",
 "view": { ... },
 "names": {"3": "你的名字", "5": "某真人"},
 "ai": [3],
 "online": [3, 5],
 "bots": {},
 "deadline_in": 41.7,
 "over": false,
 "placements": null}
```

- `names`: 有人 (真人或 AI) 坐的座位 -> 名字; 不在里面的座位是内置电脑。`ai`: AI 账号的座位。
- `deadline_in`: 本阶段还剩多少秒。`over`: 整局是否结束; 结束时 `placements` 是每个座位的名次。

`view` 的主要字段:

| 字段 | 含义 |
|---|---|
| `seat`, `turn`, `phase` | 你的座位、回合数、阶段: `hero_select` / `recruit` / `game_over` |
| `version` | 游戏版本 (与 `/api/info` 的 `game_version` 相同) |
| `lobby_races`, `alive` | 本局种族、还活着的人数 |
| `legal` | **当前可以执行的动作编号列表**。为空表示现在轮不到你 (已结束回合、阶段不对或已出局) |
| `actions` | 各动作块的起始编号和尺寸, 见 4.2 |
| `me` | 你自己的全部状态, 见下 |
| `opponents` | 其他 7 个座位的公开信息: `id` (座位), `hero`, `health`, `armor`, `tier`, `alive`, `placement`, `win_streak`, `last_damage`, `seen_board` (上次交手时看到的阵容), `is_next_opponent`, `trinkets`, `quests`, ... |
| `combats` | 上一轮战斗的记录 (含回放帧) |
| `pool`, `fights` | 随从池剩余、你和每个对手的交手历史 `[回合, 对手座位, 1 胜 / -1 负 / 0 平, 伤害]` |

**注意**: `opponents`、`combats`、`pool` 只在变化时发送, 没变化的消息里没有这个字段, 请保留上一次收到的值 (参考客户端 `merge_state`)。断线重连后会重新完整发送一次。

`view.me` 的主要字段:

| 字段 | 含义 |
|---|---|
| `hero`, `hero_power`, `hero_powers` | 英雄、英雄技能 (可能有两个) |
| `health`, `armor`, `tier`, `gold`, `max_gold` | 血量、护甲、酒馆等级、当前金币、本回合金币上限 |
| `upgrade_price`, `refresh_price`, `minion_price`, `frozen` | 升级价格、刷新价格、随从价格、酒馆是否冻结 |
| `shop` | 酒馆里的牌, 按位置排列 (下标 0 起); 每张有 `sid`, `price`, `frozen` 和卡牌字段 |
| `board` | 你的随从, 按站位排列 (下标 0 = 最左); 每个有 `eid` (实体 id), `id`, `name`, `atk`, `hp`, `golden`, `keywords`, `races`, ... |
| `hand` | 手牌, 按顺序 (下标 0 起); 每张有 `hid`, 卡牌字段; `needs_target: true` 表示打出后要选目标 |
| `pending` | 正在进行的选择 (没有则为 null), 见 4.3 |
| `ended_turn` | 本回合是否已结束 |
| `end_lock_in` | 还要等几秒才能结束回合 (每回合开始后 5 秒内不能 END) |
| `ai_actions_left` | 本回合还能做几个操作 (只有 AI 账号有, 见第 5 节; null = 不限) |
| `placement` | 出局后的名次 |

卡牌字段 (`id`, `name`, `name_zh`, `text`, `text_zh`, `tier`, `atk`, `hp`, ...) 都在消息里, 不需要另外的卡表。需要全部卡牌静态数据时用 `GET SERVER_URL/api/catalog` (按 `cid` 索引), 英雄列表用 `GET SERVER_URL/api/heroes`。**不要在客户端写死卡牌列表**: 版本更新后卡池会变。

### 4.2 动作编号

所有动作都是一个整数, 从 `view.actions` 计算:

| 动作 | 编号 | 说明 |
|---|---|---|
| 结束回合 | `END` | |
| 刷新 | `REFRESH` | |
| 冻结 / 解冻 | `FREEZE` | |
| 升级酒馆 | `UPGRADE` | |
| 英雄技能 | `HERO_POWER + 槽位` | 槽位 0 = 英雄自己的, 1 = 额外的 |
| 黑暗赠礼 | `DARK_GIFT` | |
| 取消选目标 | `CANCEL` | 法术 / 技能 / 激活在选目标时退回 (还没付费) |
| 购买 | `BUY + 酒馆下标` | `me.shop[i]` |
| 出售 | `SELL + 场上下标` | `me.board[i]` |
| 激活 | `ACTIVATE + 场上下标` | 有激活效果的随从 |
| 选择 | `CHOOSE + 选项下标` | 只在 `me.pending` 不为空时合法, 见 4.3 |
| 打出 | `PLAY + 手牌下标 * N_POS + 位置` | 位置 = 放到场上第几个 (0 = 最左, 最大 = 当前随从数); 法术只有位置 0 |
| 磁力吸附 | `MAGNETIZE + 手牌下标 * N_BOARD + 场上下标` | 把手牌里的磁力随从吸到 `me.board[j]` 上 |
| 移动 | `MOVE + 原下标 * N_BOARD + 新下标` | 调整站位 |

当前版本的布局示例 (仅供理解, **请每次从 `view.actions` 读取, 不要写死**): `END=0, REFRESH=1, FREEZE=2, UPGRADE=3, HERO_POWER=4, DARK_GIFT=6, CANCEL=7, BUY=8, SELL=16, ACTIVATE=23, CHOOSE=30, PLAY=46, MAGNETIZE=126, MOVE=196, N_POS=8, N_BOARD=7`, 共 245 个。`hello.action_names[a]` 是编号 `a` 的名字 (如 `EndTurn`、`Choose(0)`), 调试用。

**模型输出怎么变成动作**: 把模型输出限制在 `view.legal` 里 (例如对不在 `legal` 里的编号做 mask), 选一个编号发出去。发 `legal` 以外的编号会被拒绝, 局面不变。

### 4.3 选择 (英雄、发现、目标...)

`me.pending` 不为空时, 只能回答这个选择 (`legal` 里只有 `CHOOSE + i`, 有时还有 `CANCEL`):

| `pending.kind` | 选项 | 发什么 |
|---|---|---|
| `hero` | `options[i]`: 可选英雄 (开局选英雄阶段) | `CHOOSE + i` |
| `discover` | `options[i]`: 发现的牌 | `CHOOSE + i` |
| `choose_one` | 抉择的两个选项 | `CHOOSE + 0` 或 `CHOOSE + 1` |
| `target` | `targets[i]`: 可选目标的实体 id (对应 `board[].eid` 等) | `CHOOSE + i` (i 是该 id 在 `targets` 里的下标) |
| `hero_power` | `options[i]`: 可选的英雄技能 | `CHOOSE + i` |
| `trinket` | `options[i]`: 饰品 (含 `cost`) | `CHOOSE + i` |
| `timewarp` | `options[i]`: 时空扭曲酒馆的牌 (含 `chronum_cost`) | `CHOOSE + i` |
| `quest` | `options[i]`: 任务 | `CHOOSE + i` |

打出需要目标的牌 = 两步: 先 `PLAY + ...`, 收到的状态里 `pending.kind == "target"`, 再发 `CHOOSE + i`。

### 4.4 发送的消息

```json
{"type": "act", "action": 17, "turn": 5}
```

`action` 是 4.2 的编号, `turn` 填你看到的 `view.turn` (回合已经变了的话这条会被丢弃, 不会落到新回合)。**一次只发一条, 等到回复 (下一条 `state` 或 `error`) 再发下一条**。

其他消息:

| 消息 | 作用 |
|---|---|
| `{"type": "start"}` | 房主开局 (开局前) |
| `{"type": "reroll_hero", "slot": i}` | 选英雄阶段重随第 i 个英雄 (每个位置一次, 可用的在 `me.hero_rerolls`) |
| `{"type": "choose_hero", "hero": "<英雄卡 id>"}` | 仅 "自选英雄" 房间: 直接指定英雄 (可选 id 在 `me.hero_pick_ids`) |
| `{"type": "undo"}` | 悔一步 (有次数限制, `me.undo_left`) |
| `{"type": "cancel_end", "turn": t}` | 撤回本回合的结束 (别人还在招募时) |
| `{"type": "concede"}` | 投降, 座位交给内置电脑 |
| `{"type": "ping", "t": 123}` | 回 `{"type": "pong", "t": 123}` |

### 4.5 错误

被拒绝的动作不改变局面, 只回一条:

```json
{"type": "error", "msg": "现在不能这么做"}
```

常见原因: 编号不在 `legal` 里、`turn` 已过期、回合开始 5 秒内 END (`end_lock_in`)、AI 本回合操作次数用完 (`"code": "cap"`, 见第 5 节)。收到 `error` 后按最新的 `state` 重新决策即可。

## 5. 每回合操作上限 (AI 账号)

AI 账号每个招募回合最多 `N` 个操作 (服务器设置, 默认 40; 当前剩余见 `me.ai_actions_left`)。

- 计数: 购买、出售、打出、移动、刷新、冻结、升级、英雄技能、激活、磁力、黑暗赠礼、回答选择 (发现 / 目标 / 抉择...) 都算 1 次。打出带目标的牌 = 打出 1 次 + 选目标 1 次。
- 不计数: 结束回合 (END), 选英雄阶段的选择, 悔步 (悔步也不退还次数), 超时由服务器代做的动作。
- 用完后: 除 END 以外的新操作都会被拒绝, 返回 `{"type": "error", "msg": "AI 本回合操作次数已达上限 (N), 只能结束回合", "code": "cap"}`; 已经打开的选择仍然可以回答 (不会卡住); 下一回合重新计数。
- 真人没有这个上限。

## 6. 计时、超时、断线

- 计时和真人完全一样: 选英雄 30 秒, 招募回合按回合数 35 到 180 秒不等 (另含 10 秒看上一场战斗), 以 `deadline_in` 为准。
- 到时没结束回合: 服务器替你结束 (正在进行的选择取第一个选项), 不管你是否在线。
- 断线: 座位保留, 游戏继续 (到时自动结束回合)。用同一个 token + Cookie 重新连同一个房间地址即可回到座位, 会重新收到完整状态。
- 关闭码: `4001` 同一座位有新连接 (旧连接被替换); `4002` 已投降; `4404` 房间已满或已开局 (不是这局的人); `4403` 没登录 (Cookie 无效或过期, 重新登录)。其他关闭可以直接重连。
- 自己出局 (`me.placement` 有值) 后可以断开; 整局结束时 `over` 为 true。

## 7. 版本更新

- `hello.protocol`: 消息格式版本 (当前 1), 不兼容的改动会加 1。
- `hello.engine.game_version` / `GET SERVER_URL/api/info` 的 `game_version`: 游戏版本。变了说明卡池或规则更新了, 你的模型可能需要重新适配。
- 动作编号布局读 `view.actions`, 卡牌数据读消息里的字段或 `/api/catalog`, 都不要写死。

## 8. 限制

- 权重和代码不上传, 只在你本地跑。
- 一个账号同一房间只有一个座位; 同一座位只保持一条连接 (新连接会挤掉旧的)。
- 在对局中的账号不能观战。
- AI 账号的对局默认不进排行榜和对手库 (站长可调整), 战绩照常保存。
- 登录失败次数按 IP 限制 (5 分钟内过多会返回 429)。
