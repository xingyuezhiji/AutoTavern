# TavernGym 读懂 (卡 Z2 第 1 步)

对象: AutoTavern fb61201 (2026-10-25, MIT) 的 `crates/taverngym`。路径相对仓库根; 行号以 fb61201 为准。只读, 没改他任何文件。
同内容两处: Mac `~/Documents/battleground/docs/autotavern-read.md`, devbox `D:\user\projects\autotavern\docs\read.md`。
"他的约定" = 作者自述是模拟器取舍, 非官方规则; 原文出处一并给出。

## 1. 引擎结构

| 模块 | 职责 | 出处 |
|---|---|---|
| cards | `CardDb` (嵌入 `data/cards.json`), `CardId` = 表内稠密下标, 金色/普通互链, 池标志, `cardid!` 缓存 | `src/cards.rs:62` (`CardId`), `:283` (`db()`), `:396-410` (get/find/iter); ARCHITECTURE.md "Card data and game state" |
| config | `RulesConfig`: 所有非公开数值, 每字段注释写证据等级 | `src/config.rs:18-224` |
| state | Minion / Item / HandCard / ShopSlot / Player / PlayerStats / Pool / Pending | `src/state.rs:126` (Minion::new), `:786` (HeroPowerState), `:1043` (Player::new) |
| engine | `Game` + 效果上下文 `Ctx` (summon / buff / damage / 死亡 / 事件 / 手牌 / 金币 / 发现) | `src/engine.rs:73-136` (Game 字段), `:851` (new_minion), `:1956` (resolve_deaths), `:4492` (emit) |
| recruit / combat / flow | 招募动作与价格; 自动战斗; 开局、回合、配对、淘汰 | `src/combat.rs`, `src/flow.rs:90` (Game::new) |
| event / script / content | 事件掩码; `Script` 钩子表; 一卡一脚本 (content/ 59 个文件) | `src/script.rs:475` (`implemented`), ARCHITECTURE.md "Scripts" |
| actions / obs | 245 动作 + 精确合法掩码; 玩家视角观测 | `src/actions.rs:28-50`, `src/obs.rs:14-56` |
| env / batch / bot | SoloEnv, BatchEnv, 启发式 bot | `src/env.rs:37`, `src/batch.rs:153`, `src/bot.rs` |
| experimental / debug / invariants | 可选规则; JSON 视图 + DebugCmd; 状态不变量 | `src/debug.rs:961-1112` (DebugCmd), `:1122` (run_debug) |
| rng / types / guard / workers | xoshiro256** (SplitMix64 播种, 自实现); 共享类型; 栈保护; 线程 | `src/rng.rs:23`, `src/types.rs:29` (Races::NAMES), `:121` (Kw::NAMES) |

- Game 持有: cfg / seed / rng / turn / phase / players / 共享 pool / 大厅 (种族、Deity、黑暗悖论形态、随从/法术/饰品/黑暗之赐/英雄 universe) / 配对 / 淘汰顺序 / 战斗记录 / `card_table` 指纹 / `turn_alive` (`src/engine.rs:73-136`)。全是 pub 字段, `Clone` 即独立副本, serde 即精确存档 (ARCHITECTURE.md "Determinism, save and load")
- Ctx 两侧 arena: 招募期 `Game::with_recruit` 把行动方随从移到 side 0, 结束后移回 (`src/engine.rs:218-231`); 战斗时双方随从克隆进 side 0 / 1, 战斗不直接改持久随从, 永久增益走 `buff_perm` / `give_kw_perm` 同步回持久副本 (ARCHITECTURE.md "The effect context")
- 玩家级 "本局任意位置" 加成是 `PlayerStats` 计数器, `bump_player_stat` 改后经 `apply_bonuses_to` 重同步 (同上)。这点决定了第 4 步 bridge 的主要转换缺失 (第 5 节)

## 2. 规则版本

| 项 | 值 | 出处 |
|---|---|---|
| 客户端 | 36.6.3.253932 | `src/lib.rs:50` (`GAME_VERSION`), README.md |
| 服务器规则 | 36.6.3 | `src/lib.rs:52` (`SERVER_RULES_VERSION`) |
| 卡牌表来源 | 36.6.1 客户端 253216 内容包 (不分发) + `tools/overlays/36.6.3.json` (hsdata / HearthstoneJSON 253932) | `cards.json` meta; TAVERNGYM.md "Card data" |
| overlay 内容 | 325 张卡的数值/文本改动; 池: 英雄 +BG23_HERO_306 / BG34_HERO_000 / BG34_HERO_004, 随从 +BG33_828 / BG34_403、-BG34_683 / BG26_537, 时空扭曲大量移除 | `tools/overlays/36.6.3.json` (`cards` / `pools`) |
| 卡表规模 / 指纹 | 3983 张, `CardDb::fingerprint` = 9656b149b0ad6da7 (FNV-1a, devbox 实测) | `src/cards.rs:273,375-384`; bridge `--info` |
| 我们 | hearthstone-next `native/data/catalog.json`: build 254477, baseBuild 251332, patch "36.6.1-preview" | catalog `rules` / `seasonMeta` |

与我们 254477 的差距 (实测, 只比了数值和池, 文本未比):
- 随从池: 我们 243, 他 245 = 我们 243 + BG33_828 + BG34_403 (正是他 overlay 加的两张); 我们 243 张的 星级/攻/血 与他完全一致 (0 处差异) (`D:\user\data\autotavern-eval\card_diff.json`)
- 酒馆法术池: 我们 66 是他 70 的子集, 他多 BG28_507 / BG31_889 / BG31_896 / BG34_272
- 英雄: 我们 catalog `rules.heroBans` 含 BG23_HERO_306 / BG34_HERO_004 / BG34_HERO_000, 他 overlay 把这三个加进池
- 升级费用: 我们 upgradeCost [5,7,8,9,10], 他 `upgrade_costs` [5,7,8,11,11,10] (`src/config.rs:33`)
- 推断 (未验证): 我们的数据是 "254477 构建 + 36.6.1 预览池定义", 他的是 "253932 构建 + 36.6.3 服务器池"。也就是说两边差的主要是 36.6.3 服务器侧补丁 (池与费用), 不是客户端构建号先后。254477 vs 253932 的卡牌文本逐张对比需要下载 HearthstoneJSON 253932, 本卡没做 (卡 G 的 `docs/update-254477.md` 是 251952 -> 254477, 不覆盖 253932)

## 3. 战斗流程 (`src/combat.rs`)

| 项 | 他的实现 | 出处 | 我们 (仅已知) |
|---|---|---|---|
| 先手 | 随从多的一方; 相等比酒馆等级, 高者先; 再相等随机 | `combat.rs:317-327` | 随从多的一方, 相等随机 (卡 P report.md 第 1 节 "先手" 行) |
| 战斗开始次序 | 饰品 + 任务奖励 + 任务 -> 英雄技能 -> 酒馆法术的 "战斗开始" 效果 (NEXT_COMBAT 按层数各一次后清掉) -> 手牌随从 (未锁定, 左到右) -> 场上随从 (两侧快照后各自跑); 每段先手方先; 每个效果后 resolve_deaths。注释写依据 "official 30.6 notes" | `combat.rs:331-458` | fix-h5: 饰品 -> 英雄技能 -> 手牌法术 -> 随从 (卡 Z2 背景) |
| 攻击者 | 最左侧有攻击力且本轮未攻击的随从; 风怒 2 次, 超级风怒 4 次 | `combat.rs:475` (next_attacker), `:522` (attack_count) | UNKNOWN |
| 目标 | 有嘲讽随机选嘲讽, 否则随机选非潜行 | `combat.rs:498` (pick_target) | UNKNOWN |
| 伤害事件延后 | 一次攻击交换双方都结算完伤害后才发出伤害事件 | ARCHITECTURE.md "Events"; `combat.rs:584` (do_attack) | UNKNOWN |
| 死亡结算 | `resolve_deaths` 循环到稳定 (<=64 轮), 每轮先手方先: 1 移除死者记 DeadRecord; 2 发 Died / Killed; 3 非战斗时还池; 4 亡语 x `deathrattle_mult`; 5 复生在召唤物右侧 (1 血新卡); 6 复仇按每次死亡 tick; 7 战斗中检查 Deity 觉醒。"有空位时召唤" 等最外层结算完 | `engine.rs:1956`; ARCHITECTURE.md "Death resolution" | UNKNOWN |
| 圣盾 / 剧毒 | 圣盾可吸收多次 (`shield_hits` / `shield_max`); 烈毒被第一次造成伤害的命中用掉 (顺劈对所有目标都带) | `engine.rs:1767-1768`; ARCHITECTURE.md "Death resolution" | UNKNOWN |
| 奥秘 | `Player::secrets` (<= 5), 事件次序里排在 任务奖励 之后、任务之前 | `state.rs:909`; ARCHITECTURE.md "Events"; `debug.rs:1090` (AddSecret 只收 `TB_Bacon_Secrets_*`) | 卡 AR 最小档 5 个 |
| 伤害 | 胜方酒馆等级 + 存活随从星级和; 上限 `damage_caps` (1,5) (4,10) (8,15), 仅当回合开始时存活 > `damage_cap_until_alive` 4 人 | `combat.rs:136-146,280-285`; `config.rs:111-112,259-260,477` | 同口径 (卡 P report.md 第 1 节) |
| 平局 / 截断 | 一方空或双方都不能攻击即结束; 双方都空 = 平; 只剩潜行且对方攻不到 = 规则平; `max_combat_attacks` 400、死亡轮上限、`max_effect_depth` 64、2 个空转轮 -> 截断平局, 计 `truncated_combats` | `combat.rs:218-290`; `config.rs:115-117,261` | UNKNOWN |
| 观测后续跑 | `simulate_combat_after_start` 从 "开战效果后、第一次攻击前" 的可见局面接着打, 先手用观测值 | `combat.rs:79-88,295` | 无对应 |

## 4. 观测与动作空间

动作 245 (`src/actions.rs:50`; TAVERNGYM.md "Actions" 表): 0-3 结束/刷新/冻结/升级; 4-5 英雄技能 2 槽; 6 黑暗之赐按钮; 7 取消目标; 8-15 买; 16-22 卖; 23-29 激活; 30-45 选项 16 个; 46-125 出牌 (手牌 10 x 位置 8); 126-195 磁力 (手牌 10 x 随从 7); 196-244 移动 (7 x 7)。

观测 3227 浮点 (`src/obs.rs:14-42`, 按常量逐项算):

| 块 | 大小 | 算式 |
|---|---|---|
| 全局 | 53 | GLOBAL_F = 42 + 11 种族 |
| 任务 | 6 | 3 x 2 |
| 待选类型 | 9 | PENDING_KINDS |
| 己方随从 | 217 | 7 x MINION_F (31 = 8 + 12 关键词 + 11 种族) |
| 手牌 | 400 | 10 x ITEM_F (40 = 9 + 31) |
| 酒馆 | 320 | 8 x 40 |
| 选项 | 640 | 16 x 40 |
| 对手公开状态 | 63 | 7 x 9 |
| 对手上次所见随从 | 1519 | 7 x 7 x 31 |

卡索引 124 (`src/obs.rs:44-56`): 英雄 1 + 技能 2 + Deity 等 2 + 任务 9 + 奥秘 5 + 随从 7 + 手牌 10 + 酒馆 8 + 选项 16 + 饰品 8 + 对手英雄 7 + 对手随从 49; 编号 `CardId + 1`, 0 = 空 (`src/obs.rs:58`)。对手随从只给 "上次与之交手时看到的" (`Game::known_board`, `src/flow.rs:894`), 不给手牌和没交过手的阵容 (ARCHITECTURE.md "Interface")。

## 5. RulesConfig (config.rs, 62 个字段; 卡里写 60, 实数 62, 其中 experimental_mode / hero_bans / freeze_presses_per_turn 取默认时不序列化)

默认值由 bridge `--info` 打印 `RulesConfig::default()` 实测。我们一列只填已核实的, 其余 UNKNOWN。

| 行 | 字段 | 默认值 | 含义 | 我们 |
|---|---|---|---|---|
| 21 | num_players | 8 | 座位 | 8 |
| 22 | content | Implemented | 池只放已实现卡 | UNKNOWN |
| 25 | start_gold | 3 | 起始金币 | UNKNOWN |
| 26 | gold_increment | 1 | 每回合 +1 | UNKNOWN |
| 28 | gold_refill_cap | 10 | 自然上限 | UNKNOWN |
| 29 | buy_cost | 3 | 买 | UNKNOWN |
| 30 | sell_value | 1 | 卖 | UNKNOWN |
| 31 | refresh_cost | 1 | 刷新 | UNKNOWN |
| 33 | upgrade_costs | [5,7,8,11,11,10] | 升到 2..7 本 | [5,7,8,9,10] (catalog upgradeCost) |
| 34 | upgrade_discount_per_turn | 1 | 每回合降价 | UNKNOWN |
| 35 | max_regular_tier | 6 | 常规最高本 | UNKNOWN |
| 39 | shop_minion_slots | [3,4,4,5,5,6,6] | 各本随从槽 | [3,4,4,5,5,6] (catalog shopSize) |
| 41 | shop_spell_slots | 1 | 法术槽 | UNKNOWN |
| 46 | shop_max_cards | 7 | 酒馆上限 | UNKNOWN |
| 49 | board_size | 7 | 场上 | 7 |
| 50 | hand_size | 10 | 手牌 | UNKNOWN |
| 53 | pool_copies_by_tier | [15,15,13,11,9,7,5] | 每本份数 (wiki.gg 36.6.0) | [15,15,13,11,9,7] (catalog poolCopies) |
| 57 | spell_copies_by_tier | [5,7,9,11,9,7] | 法术份数 | UNKNOWN |
| 61 | strict_pool_tag | true | 排除 pool tag >= 2 (只有 BG25_013) | UNKNOWN |
| 64 | excluded_cards | [] | 手工排除 | catalog bannedMinions [BGS_121] |
| 68 | hero_power_discover_excluded | 3 个 | 发现技能排除 | UNKNOWN |
| 72 | silas_ticket_pct | 30 | 希拉斯票概率 | UNKNOWN |
| 77 | lobby_races | 5 | 每局种族数 | 5 |
| 81 | aberration_forced | false | 36.6.3 起畸变怪不强制 | UNKNOWN |
| 85 | lobby_types | [] | 强制种族 | - |
| 86 | hero_choices | 2 | 英雄选项 | UNKNOWN |
| 90 | hero_type_filter | true | 种族英雄按种族 | UNKNOWN |
| 95 | guaranteed_heroes | [BG36_HERO_000, BG36_HERO_002] | 保底新英雄 | UNKNOWN |
| 101 | hero_pool | [] | 实验用 | - |
| 107 | hero_bans | [] | 实验用 | catalog heroBans 5 个 |
| 111 | damage_caps | [(1,5),(4,10),(8,15)] | 伤害上限 | 同 (卡 P 第 1 节) |
| 112 | damage_cap_until_alive | 4 | <= 4 人无上限 | 同 |
| 115 | max_combat_attacks | 400 | 安全截断 | UNKNOWN |
| 117 | max_effect_depth | 64 | 嵌套上限 | UNKNOWN |
| 120 | lesser_trinket_turn | 6 | 小饰品回合 | UNKNOWN |
| 121 | greater_trinket_turn | 9 | 大饰品回合 | UNKNOWN |
| 122 | trinket_choices | 4 | 饰品选项 | UNKNOWN |
| 126 | trinket_type_min | [2,3] | 种族饰品门槛 | UNKNOWN |
| 129 | trinket_pivot_discount | 2 | 转型饰品折扣 | UNKNOWN |
| 134 | trinket_likely_pct | 200 | "更可能" 权重 (4 天客户端观测) | UNKNOWN |
| 140 | effect_casts_count | false | 效果施法算施法 | UNKNOWN |
| 141 | dark_gift_unlock_turn | 3 | 黑暗之赐解锁 | UNKNOWN |
| 145 | dark_gift_rare_pct | 50 | 稀有赐权重 (猜) | UNKNOWN |
| 148 | harpy_rally_mult | 2 | 鹰身之爪对集结随从 | UNKNOWN |
| 149 | dark_gift_cost | 3 | 费用 | UNKNOWN |
| 150 | dark_gift_uses | 3 | 次数 | UNKNOWN |
| 151 | dark_gift_choices | 3 | 选项 | UNKNOWN |
| 156 | dark_gift_t9_first_t5_pct | 50 | 9 回合首选项 5 本概率 (假设) | UNKNOWN |
| 161 | dark_gift_late_t6_pct | 50 | 10 回合后 6 本概率 (假设) | UNKNOWN |
| 170 | volumizer_attached_grow | false | 磁吸音量器是否继续成长 | UNKNOWN |
| 177 | timewarp_enabled | false | 时空扭曲 (36.6.3 关) | 不做 |
| 181 | experimental_mode | false | 任务 / 伙伴 / 时空扭曲 | 不做 |
| 183 | timewarp_turns | [6,9] | 扭曲回合 | - |
| 186 | timewarp_chronum | 2 | 每次时计 | - |
| 189 | timewarp_type_min | [2,3] | 扭曲种族门槛 | - |
| 192 | triple_copies | 3 | 三连 | 3 |
| 195 | deity_threshold | 4 | Deity 觉醒 | UNKNOWN |
| 201 | max_turns | 100 | 回合上限 (安全) | UNKNOWN |
| 205 | max_actions_per_turn | 200 | 动作上限的上界 | UNKNOWN |
| 212 | turn_action_caps | [] | 每回合动作上限 | UNKNOWN |
| 220 | freeze_presses_per_turn | 10 | 冻结按钮次数 | UNKNOWN |
| 223 | record_log | false | 事件日志 | - |

## 6. 未实现内容 (`docs/CONTENT.md`, bridge `--info` 实测)

- CONTENT.md 概览表 (CONTENT.md:8-16): 商店随从 244 (239 scripted, 其余 keyword-only), 英雄 116, 酒馆法术 70, 饰品 236, 黑暗之赐 47, 时空扭曲 253, 7 星 12, "Implemented" 与 "Current candidates" 两列相等, 即候选全部实现
- 实测 (`implemented()`, `src/script.rs:475-505`): 池内英雄 116 中 115 已实现 (技能脚本也算), 池内随从 245 / 法术 70 / 小饰品 114 / 大饰品 122 全部已实现; 全表 3983 张里 Minion 2596 张只有 1275 张算实现 (池外老卡和衍生物)
- `ContentMode::Implemented` (默认) 让池只发有脚本或纯关键词文本的卡 (`src/flow.rs:149`, `config.rs:11-15`); AllVanilla 把未实现文本当白板
- `experimental_mode` 默认关: 第 4 回合全局任务、伙伴、时空扭曲及其额外动作 (`config.rs:178-181`; TAVERNGYM.md "Rules configuration"); `timewarp_enabled` 默认关 (`config.rs:172-177`)
- 7 星: 池含 7 星随从 (5 份), 只有 7 本酒馆抽 (`src/flow.rs:152-155`)
- 幽灵战: 奇数人时一人打 "最后淘汰者的最终阵容", 幽灵不掉血 (ARCHITECTURE.md "Game loop"; `debug.rs:1103` ghost_b)
- 安全截断: 第 3 节最后一行; `max_turns` 100 后按血 + 甲排名 (ARCHITECTURE.md "Safety limits")

## 7. 规则取舍自述 (他的约定, 非官方)

ARCHITECTURE.md "Rules configuration" 表逐条抄录:

| 主题 | 他的约定 (非官方) | 位置 |
|---|---|---|
| Pools | 每本份数如上; 非标准 pool tag 的候选排除 | pool_copies_by_tier, spell_copies_by_tier, strict_pool_tag, excluded_cards |
| Lobby and heroes | 10 族抽 5, 均匀; 每席 2 英雄; 种族英雄只在有该族时出 | lobby_races, lobby_types, hero_choices, hero_type_filter, hero_bans |
| Trigger multipliers | "额外一次" 按份数叠加; "两次" / "三次" 取最大 | Ctx::deathrattle_mult, battlecry_mult, end_of_turn_mult |
| Stealth-only defenders | 不可被攻击; 没人能攻击时判平 | combat::pick_target |
| Trinkets | 小饰品第 6 回合、大饰品第 9 回合, 4 选项, 阻塞, 选时付费; 逐饰品条件 | Game::trinket_offer, content::trinket_offers |
| Dark Gifts | 第 3 回合解锁, 3 费, 3 次, 3 选项; 兼容规则 | dark_gift_*, content::gift_fits |
| Optional systems | 时空扭曲关; 实验模式加第 4 回合任务、伙伴、时空扭曲 | timewarp_enabled, experimental_mode, Game::extra_action |

另外两处正文自述为模拟器约定: 事件跨来源次序 (己方先、对方后; 持久效果 -> 英雄技能 -> 饰品 -> 任务奖励 -> 奥秘 -> 任务 -> 随从左到右 -> 手牌), "the server's full order is not published" (ARCHITECTURE.md "Events"); 截断平局 "not game rules" (ARCHITECTURE.md "Safety limits")。
