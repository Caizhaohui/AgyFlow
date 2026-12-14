# 验证记录

| 环境 | 作业 | 证据 |
|---|---|---|
| qfree / vnode1 | 3503643 | 首轮提交通过 Rust 1.89、格式、Clippy、4 个单元与 10 个集成测试、release 构建 |
| qfree / vnode1 | 3503652 | Antigravity stderr 帮助的新回归在修复前按预期失败 |
| qfree / vnode1 | 3503682 | 修改版完成完整格式、Clippy、17 项测试和 release 构建 |
| qfree / vnode1 | 3503701 | R1 精确源码 revision `63335c121822d5e0df423358cd57498487a26250`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3503842 | V4.2 候选包与只读 `--policy-dir`，revision `40b4cc2a9008a51feedb888dd88ee826c87d900b`，Slurm COMPLETED / 0:0 |
| qfree / vnode1 | 3503931 | R2 门禁与契约（初版候选），revision `01445a0c62163b5bcbcdbbfb525c206234fe5f5f`，Slurm COMPLETED / 0:0 |
| qfree / vnode1 | 3504113 | 最终候选绑定修正与 R2 回归，revision `a173be08eea54cb7f4814756a432d9b4cacda6e5`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504188 | 第二轮独立审查修正，revision `211bda6e2f8922bb612d6ff62e0905e3fddc995e`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504211 | 第三轮独立审查修正，revision `acafa4b49ce53f0ed275080c1b63989defa078c9`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504232 | 第四轮独立审查修正，revision `0f5707ea874be75d7ca4e344343c20d7ef56a08b`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504268 | 第五轮独立审查修正，revision `93634a1107ff7dc3b34986351cd8b10df7cd25c3`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504276 | 第六轮独立审查修正，revision `371f1b294ce4e7c476b485b47a0cf17b9ccf3a82`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504296 | 第七轮独立审查修正，revision `43528d621e40fee1a260e80aee3d406a39490aa1`，Slurm COMPLETED / 0:0 |
| qfree / vnode1 | 3504309 | 第八轮独立审查修正，revision `7f6cebd5d5c968af22a2a1196e0ec32d5da3732c`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504329 | 第九轮独立审查修正，精确源码 revision `e28733a128385e4b453a122de8af45baf6a70225`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504609 | AgyFlow rename 初验，HEAD `2d3adc4` 且工作树 dirty；10 单元 + 18 CLI 测试、release 和只读状态检查通过。作为 provisional evidence，不能证明某个干净提交 |
| qfree / vnode1 | 3505378 | 首次修正复验在 `cargo fmt --all --check` 发现新测试排版差异后退出 `1:0`；测试和构建未运行，随后由 commit `b83fd6f` 修复 |
| qfree / vnode2 | 3505384 | 干净 revision `b83fd6f5b07b4974cedeaff98f479d132299ee22`，Slurm COMPLETED / 0:0；格式、Clippy、10 单元 + 19 CLI、release 和隔离 CLI smoke 全部 PASS |
| qfree / vnode1 | 3505395 | 干净 revision `173ee0d081dab5bf4680d8db967e8fea1a8dc0ad`，Slurm COMPLETED / 0:0；最终隔离 fixture 修正后格式、Clippy、10 单元 + 19 CLI、release 与 launch-block smoke 全部 PASS |
| qfree / vnode2 | 3507629 | 干净 revision `ea2b1ab97b9e1365a4fc966a114d8b489474390a`，Slurm COMPLETED / 0:0；格式、Clippy、11 单元 + 18 CLI + 2 exit-code 测试、release 与隔离 smoke 全部 PASS |
| qfree / vnode1 | 3518435 | 干净 revision `81b7d9731b7926604160500b58e7713d0f5ddd5b`，Slurm COMPLETED / 0:0；格式、Clippy、11 单元 + 18 CLI + 2 exit-code、release、exact pinned source snapshot 与隔离 smoke 全部 PASS；Python 测试 30 项同样通过 |
| qfree / vnode1 | 3518581 | 干净 revision `1de17b26377b0baed2f40d39a78b7e54031395c4`；本地日志记录 pinned source integrity、31 项 Rust 与 30 项 Python 测试、release 与隔离 smoke PASS；binary SHA-256 `212531bf44cb4af052b2851e08a03eea7b674321a24fb2fcc766b42385584301`。该证据不代表独立审查或生产授权 |
| qfree / vnode1 | 3520271 | 干净 revision `13cb5db1a8293ffca02c32af66d91f53ef86bfaf`，Slurm COMPLETED / 0:0；格式、Clippy、11 单元 + 18 CLI + 3 exit-code、34 项 Python、release、authoritative gate smoke、artifact manifest 与隔离 smoke 全部 PASS |
| qfree / vnode1 | 3520333 | 干净 revision `e799419488f67a3c31714e6b68ab7383cb874f59`，Slurm COMPLETED / 0:0；格式、Clippy、11 单元 + 18 CLI + 3 exit-code、34 项 Python、release、authoritative gate smoke、artifact manifest 与隔离 smoke 全部 PASS |
| qfree / vnode1 | 3550483 | `f4189a696a54c2123dfb2d41f05b1f86acb5ad94`，Slurm COMPLETED / 0:0；格式、Clippy、13 单元 + 18 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `fd2281f8…ecf5d`，manifest `4ff91cb9…9d4d` |
| qfree / vnode1 | 3551031 | `9ee2655b16085ba328772ef440e73164716b1891`，Slurm COMPLETED / 0:0；格式、Clippy、21 单元 + 18 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `30d32e06…c8bc`，manifest `7278943e…c9ea` |
| qfree / vnode1 | 3551486 | `d78e53698c11f843c29df0f2cef7cd1128779253`（后经 amend，该 revision 已不存在），Slurm FAILED / 101:0；Clippy 阶段编译失败（约束集内残留 `slot_ok` 引用），未运行测试、未发布产物 |
| qfree / vnode1 | 3551505 | `58c7a691dec17a2783997b59d04f443ff41d2efb`，Slurm COMPLETED / 0:0；格式、Clippy、36 单元 + 18 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `9cd8fe97…cffa`，manifest `c45fd57b…b3ce` |
| qfree / vnode1 | 3551575 | `b4a4c6763292ad05eb490e52f5722914a852bc50`，Slurm COMPLETED / 0:0；格式、Clippy、40 单元 + 18 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `d82d7fcd…a9f56`，manifest `9b776506…9b1a49` |
| qfree / vnode1 | 3551627 | `1d73ef00203c51463c5fa9f5af1b092b05c6e125`，Slurm COMPLETED / 0:0；格式、Clippy、41 单元 + 18 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `a28deb55…5a67`，manifest `7b9f9ba7…4549` |
| qfree / vnode1 | 3551652 | `d882056c29cf8b0f532acabdad78c6519f30a569`，Slurm COMPLETED / 0:0；格式、Clippy、41 单元 + 18 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `b731dbfc…c8c3`，manifest `6526ddfc…a986` |
| qfree / vnode1 | 3551672 | `c97b0472b5e905cc583047966cc26c7b4b72e700`，Slurm COMPLETED / 0:0；格式、Clippy、41 单元 + 18 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `0326eb00…5d9d`，manifest `31995200…9d4e` |
| qfree / vnode1 | 3551717 | `8a59c9c5f0c1ab5715d895bd3d4e8b0c27c0feef`，Slurm FAILED / 101:0；Clippy 阶段拒绝 3 处（`single_match`、`redundant_guards`、`unwrap_used` 命中 `unwrap_err`），未运行测试、未发布产物；已由 `ca536d4` 修复 |
| qfree / vnode1 | 3551722 | `ca536d455781c78cb89dff94a5c214e1392aaab7`，Slurm FAILED / 101:0；单元测试 43 通过 / 11 失败——`toml::Value::from_str` 只解析 TOML 值而非文档，Profile 正文全部解析失败；已由 `93d80da` 改为 `toml::from_str::<toml::Table>` |
| qfree / vnode1 | 3551732 | `93d80da98d86e1eac7426f40e6d6758f8310c593`，Slurm FAILED / 101:0；Clippy 与 54 项单元测试通过，CLI 20/21 失败（`config_validate_rejects_unknown_names_and_symlinked_sources`：缺失的 Profile 被报成 `PROFILE_PATH_INVALID` 而非 `PROFILE_UNKNOWN`）；已由 `901fcf7` 修复；未发布产物 |
| qfree / vnode1 | 3551742 | `901fcf7ed2351c262618023bce9e030f545e5376`，Slurm COMPLETED / 0:0；格式、Clippy、54 单元 + 21 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `0209b8f2…4d44`，manifest `c656e930…1dcd` |
| qfree / vnode1 | 3551785 | `a1bb2aeae20db7cbd85dfa6f0d447523113b9305`，Slurm COMPLETED / 0:0；格式、Clippy、55 单元 + 25 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `a9cefb86…3be9`，manifest `5aa0962d…7740` |
| qfree / vnode1 | 3551919 | `608ec6b11e4a9d1af32b38e8706f6af3d33289ae`，Slurm COMPLETED / 0:0；格式、Clippy、57 单元 + 26 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `c958bac7…c9a8`，manifest `b4a50063…f814` |
| qfree / vnode1 | 3551942 | `41d1d2a850eb796a1e6524958d85a079bdbd2cd2`，Slurm FAILED / 101:0；编译失败（`check_model` 生命周期、三处 `violation` 参数类型、Registry 测试构造器缺 `provider`），未运行测试、未发布产物 |
| qfree / vnode1 | 3551948 | `0233b3eac8ce0a77cd69bc8c26e4739b6ef82c8d`，Slurm FAILED / 101:0；编译失败（`limits` 按值取 `profile.defaults`），未运行测试、未发布产物 |
| qfree / vnode1 | 3551954 | `2a8b14a28d6f83ce163082640dec6a5923a811e6`，Slurm FAILED / 101:0；Clippy 拒绝死代码（`Baseline.effort`、`policy::baseline`）与显式解引用，未运行测试、未发布产物 |
| qfree / vnode1 | 3551965 | `c7635ca7d57eac8d1de8ff7a3118e6e7aaaaf1a5`，Slurm COMPLETED / 0:0；格式、Clippy、67 单元 + 26 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `90c00544…be60`，manifest `814cda28…5383` |
| qfree / vnode1 | 3552168 | `4ef1c03ced4b7c41d1a72d381b0050429efc9727`，Slurm FAILED / 101:0；编译失败（`resolve` 的 `Result` 未在尾部传播，`canonical` 结果被直接当 `String` 使用），未运行测试、未发布产物 |
| qfree / vnode1 | 3552182 | `709eb1badbb48d52f796337c335546e1356a242d`，Slurm COMPLETED / 0:0；格式、Clippy、69 单元 + 26 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `ce742b37…c9db`，manifest `c60e9ebf…7fcc` |
| qfree / vnode1 | 3552263 | `d49ce4c...`（提交前工作树未入库，脚本归档 HEAD），Slurm COMPLETED / 0:0；重复验证已通过 revision，69 单元 + 26 CLI + 3 exit-code、34 项 Python；**不覆盖**复审修复代码 |
| qfree / vnode1 | 3552270 | `f345801eb0825fdfd47ba8640980a761f33f0bab`，Slurm FAILED / 101:0；编译失败（`resolve` 内 `policy::baseline` 未用全路径，模块未导入），未运行测试、未发布产物 |
| qfree / vnode1 | 3552287 | `011b876a884c80161c5c1b7449a725809d3681d8`，Slurm FAILED / 101:0；编译失败（派生 baseline 未加借用），未运行测试、未发布产物 |
| qfree / vnode1 | 3552306 | `d8879a77cd03fd75860f813cc3901691571179ac`，Slurm FAILED / 101:0；单测失败（reviewer 回退用例漏断言 `PROFILE_NOT_AUTHORIZED`，74/75），未发布产物 |
| qfree / vnode1 | 3552319 | `a7d49dd2288ba62c26f20b3f040ca97d8cbc2cf5`，Slurm COMPLETED / 0:0；格式、Clippy、75 单元 + 26 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `e573d96e…0dbd`，manifest `e5a6c838…3dcc` |
| qfree / vnode1 | 3552459 | `9113912...`，Slurm FAILED / 101:0；编译失败（`gate` 测试仍导入已不再使用的 `Runtime`），未运行测试、未发布产物 |
| qfree / vnode1 | 3552467 | `9f60d3c...`，Slurm FAILED / 101:0；单测失败（fallback 标识符用例误改主模型 `model_id` 前缀；Scientist effort 用例受同一模型的 Reviewer 回退影响，78/80），未发布产物 |
| qfree / vnode1 | 3552513 | `026960b...`，Slurm FAILED / 101:0；单测失败（标识符替换仍未限定行尾，79/80），未发布产物 |
| qfree / vnode1 | 3552534 | `964fafa041122c34c500e7d1674f22cdc31907f7`，Slurm COMPLETED / 0:0；格式、Clippy、80 单元 + 26 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `8110bdb2…75f5`，manifest `4d9242ba…24ed` |

作业 `3551742` 验证 4A-3 增量 3.1（Profile 文档解析与规范化指纹）：`src/profile.rs` 严格 TOML 文档解析、关闭字段集、64 KiB 上限、`$XDG_CONFIG_HOME/agyflow/profiles` 的逐分量 `NOFOLLOW` 读取、违规路径脱敏、Schema §7.1 规范化 JSON 与 `agyflow/profile/v1` 域分离指纹。`agyflow config validate --profile <name>` 仅报告结构阶段（`stage = "STRUCTURE"`、`authorization = "NOT_AUTHORIZED"`、`binding = "NOT_BOUND"`、`pending = RESOLVE/AUTHORIZE/BIND`），有效来源返回 0；未知、缺失、穿越、符号链接、超限与编码来源均失败关闭（退出码 2）。单元测试由 41 增至 54，CLI 由 18 增至 21。发布二进制 SHA-256 为 `0209b8f23c3fdc3b1598ca4e23502d1094138d37a0cbbfaee24c9eceaf444d44`，`MANIFEST.json` SHA-256 为 `c656e9302124d7548730de55a693f0974e2c278268069e127c68995099aa1dcd`，日志为 `target/slurm-3551742.log`。三个失败作业（Clippy 3 处、TOML 值/文档解析混淆、缺失 Profile 被误报为路径缺陷）如实保留；`3551717`、`3551722` 与 `3551732` 均未产生可用产物，退出码均为 `101:0`。

作业 `3551785` 验证 4A-3.1 独立复审（`AMEND_REQUIRED`）的修复 revision `a1bb2ae`：无 `--profile` 时不再返回 `PASS`/0，而是 `PROFILE_NOT_RESOLVED`/2；非 UTF-8 报 `PROFILE_SCHEMA_INVALID` 而非路径缺陷，BOM 显式拒绝（TOML 词法器会静默跳过），文档级错误路径统一为 `document`；不合规名称在构造路径前报 `PROFILE_NAME_INVALID`，缺失 XDG 根报 `PROFILE_UNKNOWN`，回退成员类型错误指向回退而非主绑定；规范化 JSON 失败改为错误而非空串；回退上限与执行参数范围改由内嵌约束集提供，六个槽位表与内嵌约束集交叉校验（不一致即失败关闭）。新增覆盖：64 KiB 含边界、无效 UTF-8、BOM、符号链接文件、非普通文件、R2/R7 回退上限码与仅名称文法负例。Rust 55 单元 + 25 CLI + 3 exit-code，Python 34 项。发布二进制 SHA-256 为 `a9cefb862fd1edfc65974f5137b62645617b8e8348d5c8bf45b7317f7cff3be9`，`MANIFEST.json` SHA-256 为 `5aa0962d9bf5829c49a0f8d4596c6bf334fb7a8e25f2a249057e1ba373eb7740`，日志为 `target/slurm-3551785.log`。
作业 `3551919` 验证 4A-3.1 第二次复审（`ACCEPT_WITH_LIMITATIONS`）的收尾 revision `608ec6b`：更正 `3551717` 的 revision（此前记录的对象不存在）；`slot_names` 返回 `Option`，开发者槽位不足时失败关闭而非索引；补约束集分歧、回退成员类型错误路径（`roles.<slot>.fallbacks.<key>`）、`document` 路径与缺失 XDG 根四个可失败用例；非普通文件改用 FIFO（目录用例在删除 `is_file` 守卫后仍会通过），R8 单条回退上限补第二条负例；文档改为「六槽位表与内嵌约束集交叉校验」并明确 `constraints` 为内部一致性路径、无 `--profile` 只跳过 Profile 文件。Rust 57 单元 + 26 CLI + 3 exit-code，Python 34 项；发布二进制 SHA-256 `c958bac7fa69c9a4f0559e385d42023309bb3db0340cc527c8aba8dc6e60c9a8`，`MANIFEST.json` SHA-256 `b4a50063591fbf2516176ccc368102a9617eb6664512a5b8f40fe466a24df814`，日志 `target/slurm-3551919.log`。

作业 `3551965` 验证 4A-3.2 resolver（`src/effective.rs`）：Schema §7.2 授权谓词（模型、回退 key 序列、强制 effort、Agent/Registry CLI 等式）、E1–E5（支持集、显式 effort 与 `VERIFIED` 能力、强制 effort、逐回退复算）、回退伪槽位映射与数量/顺序、能力下限、逐角色参数覆盖、`PROFILE`/`BUILTIN` provenance，以及 `agyflow/effective-config/v1` 域分离规范化指纹。支撑改动：Registry `Model.provider`（缺省即 `PROVIDER_MISMATCH`）、约束集版本/指纹/参数默认值、Agent 能力表、`policy::baseline` 的 ROUTING 归一化。Rust 67 单元 + 26 CLI + 3 exit-code，Python 34 项；发布二进制 SHA-256 `90c005447c3902873cddc1a64750e528b8f5c2c40e7383ad16e67836288abe60`，`MANIFEST.json` SHA-256 `814cda28b5664cf7f167bf53fe9ba354c7a4e32660e7439b321eac38a6da5383`，日志 `target/slurm-3551965.log`。三个中间失败作业（生命周期/类型/构造器；默认值所有权；死代码与解引用）如实保留，均未产生可用产物。命令层尚未接线，`config validate` 仍只到 `STRUCTURE`。

作业 `3552182` 验证 4A-3.2 独立复审（`ACCEPT_WITH_LIMITATIONS`）的修复 revision `709eb1b`：provenance 只在 Profile 真正声明时记 `PROFILE`（未声明的 `effort`/`fallbacks` 记 `BUILTIN`）；`PolicyRef` 字段私有且唯一构造器要求 `validation = PASS` 与 64 位十六进制指纹；未注册模型键在规范化前替换为固定标记，`fingerprint_input` 不再回显 Registry 之外的模型字符串；`resolve` 在序列化失败时返回错误而非对空串求指纹；违规项按「阶段 → 槽位 → 字段 → 码」排序。文档补全 `E` 字段集与 null/物化规则、说明 `policy = PASS` 不保证 `provider` 可解析、把跨语言向量与计划测试文件标为未落地。Rust 69 单元 + 26 CLI + 3 exit-code，Python 34 项；发布二进制 SHA-256 `ce742b37585ec373835d296e799226b3f50130737865b917e821f1721401c9db`，`MANIFEST.json` SHA-256 `c60e9ebf40587d826d12a591588b660f7f6e043ccb5b243352654d9887dc7fcc`，日志 `target/slurm-3552182.log`。中间失败作业 `3552168`（`Result` 传播）如实保留且未产生产物。

作业 `3552319` 验证 4A-3.2 第二轮独立复审（`ACCEPT_WITH_LIMITATIONS`）的修复 revision `a7d49dd`：`resolve` 自行从内嵌契约派生 ROUTING baseline（调用方无法用与已验证策略不一致的 baseline 换取授权）；`PolicyRef::new` 追加非空版本与小写 64 位十六进制约束；`SerialisationError` 实现 `Display`/`Error`；未注册 Agent 与不匹配 Provider 与模型键一样在输出与 `fingerprint_input` 前替换为固定标记；能力发现先于回退发现排序（Schema §6 步骤 8 在步骤 9 之前）；Registry 模型键改为闭合小写文法，杜绝与脱敏标记冲突。测试新增：provenance 的 winner/shadowed、`PolicyRef` 拒绝分支、agent/provider/回退脱敏、被排除模型与不安全标识符、`ESCALATION_FORBIDDEN`、缺席 Profile 的省略规则、模型键文法。文档把 §12.1 改为「计划名 / 实际测试」双列，`DESIGNED` 行标为待实现，并统一 `E` 的 authorization 取值与 provenance 信封位置。Rust 75 单元 + 26 CLI + 3 exit-code，Python 34 项；发布二进制 SHA-256 `e573d96e2025a0ae145007cfede8e725c0fbf8eb462dac5e2779bbc9a6b50dbd`，`MANIFEST.json` SHA-256 `e5a6c83861f775c69b4a57e7a4d97d17581fc0e6a81fb2e71ce223815a513dcc`，日志 `target/slurm-3552319.log`。三个中间失败作业（模块路径、借用、测试期望）如实保留且未产生产物；`3552263` 因脚本归档 HEAD 而重复验证了 `d49ce4c`，不构成新代码证据。命令层仍未接线，`config validate` 仍只到 `STRUCTURE`。

作业 `3552534` 验证第三轮复审（`AMEND_REQUIRED`）的修复 revision `964fafa`：`Policy` 增加仅由 `inspect` 设置的私有零尺寸标记，`PolicyRef::new` 要求该标记，外部模块无法再用字面量伪造已验证策略（测试夹具移入 `policy` 的 `#[cfg(test)]` 构造器）；Registry Provider 字符串采用与模型键相同的闭合文法，`[REDACTED_PROVIDER]` 不可能与真实值冲突；`PolicyRef::new` 拒绝首尾空白的版本。覆盖补齐：回退候选必须 `fallback_eligible`、回退键经过与主绑定相同的标识符检查、Architect/Reviewer/Scientist 强制 effort、`DECLARED` 能力不满足下限、原始 `model_id` 被拒、回退模型脱敏、空 baseline 不可能授权；§12.1 第三列由实际存在的测试重新生成，CLI 信封说明 `fingerprint`/`fingerprint_input` 与规范化 `E` 的关系。Rust 80 单元 + 26 CLI + 3 exit-code，Python 34 项；发布二进制 SHA-256 `8110bdb23e5e931027351c216a8e941a90e4e6d0111858f298ab3aa1475775f5`，`MANIFEST.json` SHA-256 `4d9242ba793607b35e7cb6d1b2ded4c7960ea32a9738be78a0eaec47749624ed`，日志 `target/slurm-3552534.log`。三个中间失败作业（未使用导入、夹具前缀与共用模型、行尾限定）如实保留且未产生产物。命令层仍未接线，`config validate` 仍只到 `STRUCTURE`。


表中 `COMPLETED / 0:0` 来自本地 `sacct`；独立 scheduler accounting 仍为 `UNVERIFIED`。

验证命令为 `cargo fmt --all --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked` 和 `cargo build --release --locked`。Rust 为 1.89.0。作业 `3503701` 通过 4 个单元与 13 个 CLI 集成测试；作业 `3503842` 通过 4 个单元与 14 个 CLI 集成测试；作业 `3503931` 通过 8 个单元与 16 个 CLI 集成测试；作业 `3504113`、`3504188`、`3504211`、`3504232`、`3504268`、`3504276`、`3504296`、`3504309` 与 `3504329` 通过 10 个单元与 16 个 CLI 集成测试，覆盖门禁、契约、Mock 正向路径、未知角色与 Runtime 阻断。AgyFlow 修正作业 `3505384` 在 revision `b83fd6f5b07b4974cedeaff98f479d132299ee22` 通过 10 个单元、18 个 `cli.rs` 测试和 1 个 exit-code 测试；最终作业 `3505395` 在 revision `173ee0d081dab5bf4680d8db967e8fea1a8dc0ad` 同样通过 10 个单元、18 个 `cli.rs` 测试和 1 个 exit-code 测试。作业 `3505378` 仅因 fmt 检查失败而未运行后续命令。日志分别位于 `target/slurm-3503701.log`、`target/slurm-3503842.log`、`target/slurm-3503931.log`、`target/slurm-3504113.log`、`target/slurm-3504188.log`、`target/slurm-3504211.log`、`target/slurm-3504232.log`、`target/slurm-3504268.log`、`target/slurm-3504276.log`、`target/slurm-3504296.log`、`target/slurm-3504309.log`、`target/slurm-3504329.log`、`target/slurm-3505378.log`、`target/slurm-3505384.log` 与 `target/slurm-3505395.log`。

作业 `3505384` 的 release binary SHA-256 为 `297cc1bb90217a47db20bbc59c189e99b61db7d52a678500a54a1d6e4613f9e8`。其 smoke 测试只使用临时 HOME、XDG、项目目录、候选 policy 副本和 mock Runtime。policy validation 与 binding 为 PASS，gate 为 DENY，`start` / `resume` 均为 BLOCKED 且 verified argv 为空。

较早的作业 `3505395` 的 release binary SHA-256 为 `6530bcb769682e70b72edc7457b6190a0b7f21dd5fc730a5318a84027618f006`。临时项目位于独立 Git repository，policy binding 指向仅含三个占位入口文件的 mock Runtime。策略校验与 binding PASS；项目 revision、Runtime 项目/所有权/session/conformance 均保持未验证；gate DENY，两个 launch dry-run 均 BLOCKED，verified argv 为空。

作业 `3507629` 验证干净 revision `ea2b1ab97b9e1365a4fc966a114d8b489474390a`。测试为 11 个 unit、18 个 `cli.rs` 和 2 个 exit-code 测试；格式、Clippy、release build、隔离 policy/Runtime/Git smoke 与 blocked-launch 检查均通过。Rust 1.89.0。Cargo 有效 target root 为 `/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/06_agyflow/target`。经过 smoke 的 release binary 保存在 `/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/06_agyflow/target/agyflow-verified-8965106479a44d7cadd924e3edf52f55/release/agyflow`，SHA-256 为 `cd7f51e74545cd42c45df4a75f069549f02864ad131050bcceb021d7967c7555`；job-private Cargo build tree 已由 EXIT cleanup 删除。Slurm 日志打印同一路径作为 `verified_binary_for_AGYFLOW_BIN`。后续 policy-migration 命令须显式设置该环境变量，不能依赖共享 Cargo `release/agyflow` 路径。

作业 `3518435` 验证干净 revision `81b7d9731b7926604160500b58e7713d0f5ddd5b`，覆盖多轮只读复审修正后的验证器与迁移脚本。Rust 侧仍为 11 个 unit、18 个 `cli.rs` 与 2 个 exit-code 测试；Python 侧 30 项测试通过。日志记录 `source_snapshot_materialized=exact pinned Git tree blobs` 与 `source_snapshot_integrity=exact pinned Git tree`，即工作树只从 pinned commit 的 blob 与 mode 物化，并逐文件比对。验证产物保存在 `.agyflow-verified-artifacts/` 下的 job-specific 目录，SHA-256 为 `50c90865c34039e636d36c2bfafcf0ebfa509a09e64b7e43ec808c7c7b5e3f6e`。日志位于 `target/slurm-3518435.log`。

`e28733a` 的发布二进制为 `target/release/agy-collab`，版本 0.1.0，大小 2,856,392 字节，SHA-256 为 `e26505188f4da506a98380a91f246d619263e3697f73a3f2c8840d31ab753d26`。该二进制与 `acafa4b`/`0f5707e`/`93634a1`/`371f1b2`/`43528d6`/`7f6cebd` 的构建产物相同，为第九轮审查修正后的构建产物。

作业 `3518581` 验证精确 revision `1de17b26377b0baed2f40d39a78b7e54031395c4`。日志为 `target/slurm-3518581.log`，Rust 测试为 11 unit、18 `cli.rs` 与 2 exit-code，Python 为 30 项。发布二进制位于 `.agyflow-verified-artifacts/agyflow-verified-33e94715d7394a4cbf473a8e7b39ba09/release/agyflow`，SHA-256 为 `212531bf44cb4af052b2851e08a03eea7b674321a24fb2fcc766b42385584301`。该修订只有文档变化且未独立复审。

作业 `3520271` 验证硬化学法 revision `13cb5db1a8293ffca02c32af66d91f53ef86bfaf`。Rust 测试为 11 unit、18 `cli.rs` 与 3 exit-code；Python 为 34 项。隔离 smoke 先确认授权命令拒绝 `--policy-dir`，再用 fixture 权威目录确认 gate 因六类 Runtime/契约阻断保持 `DENY`。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-12e0c173525e4ed897ca3453eef68c64/release/agyflow`，SHA-256 为 `fa13402fe450bc73e8ad2aa158351745533e6ea2fdba87c965faa4f00e311cb0`。同目录 `MANIFEST.json` 的 SHA-256 为 `c0d6c60ec8d904de8fbaa98055fe7a196c610e551cb6ac7f60ec5ae17ad2449e`，绑定 source revision、verifier hash、job ID、host triple、Python interpreter、Cargo.lock hash 和全部完成阶段。日志位于 `target/slurm-3520271.log`。

作业 `3520333` 验证独立复审修复 revision `e799419488f67a3c31714e6b68ab7383cb874f59`。测试规模与作业 `3520271` 相同；本轮增量只新增对 conformance `issues` 与 `audited_code_revision` 的阻断，root 与 release revision 一致性沿用 `13cb5db` 已有检查。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-a2256c8f5a9f4dd3a171d39519cb7216/release/agyflow`，SHA-256 为 `df7533b6cb451d3a64c2d6e51602a2ad8258184e0de1122a0dd55094c7b78b8f`；`MANIFEST.json` SHA-256 为 `564164a0ef0af9c3c931aa07aa78f72a62fcbe82e6922346bd79dc6dfbbdb9ce`。日志位于 `target/slurm-3520333.log`。

作业 `3550483` 验证第二轮复审遗留项的修复 revision `f4189a696a54c2123dfb2d41f05b1f86acb5ad94`：manifest 守卫前移到产物发布之前、binding root 失败原因可区分、conformance `issues` 条数与长度受限、audited revision 先做格式校验再交叉比对、机器可读契约新增 `CONFORMANT ⇒ issues 为空`。Rust 测试为 13 unit、18 `cli.rs` 与 3 exit-code；Python 为 34 项。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-2db91c3163d74d519c26998d25198d36/release/agyflow`，SHA-256 为 `fd2281f80486958eff635a55a11268f509119a1a4263e0baba776646e88ecf5d`；`MANIFEST.json` SHA-256 为 `4ff91cb9bb263cd07eb213a2cc68ea622c3ebcf2102faaf8a404479126bd9d4d`。日志位于 `target/slurm-3550483.log`。该作业不覆盖真实 Runtime、lease/session 或 conformance 实现。

作业 `3551031` 验证 4A-2 首个增量 revision `9ee2655b16085ba328772ef440e73164716b1891`：嵌入式约束集 `constraints/v4.2-constraints.toml`、严格解析器与冻结摘要。Rust 单元测试由 13 增至 21（新增 8 项约束集测试），CLI 18 项与 exit-code 3 项不变，Python 34 项；CLI JSON 输出经既有集成测试确认未变。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-f31b046fd1924d9a907126c4f657717a/release/agyflow`，SHA-256 为 `30d32e065ff93630617377abfff168667e4b0151b2b512826ba40bf25bf5c8bc`；`MANIFEST.json` SHA-256 为 `7278943e29d8d92009d73de125cbdb93d5326a74f2d94cab2ce289963496c9ea`。日志位于 `target/slurm-3551031.log`。该增量不覆盖 Registry 解析器外置、M3/M5/M7/M9/M10 或 Runtime 行为。

作业 `3551505` 验证 4A-2 第二个增量 revision `58c7a691dec17a2783997b59d04f443ff41d2efb`：`MODEL_REGISTRY.yaml` 解析、Provider 排除、模型标识符校验与角色授权匹配从 `src/policy.rs` 外置到 `src/registry.rs`，并新增内置 Coding Agent 能力表 `src/agents.rs`；`models_valid` 开始强制 M1/M7（Controller 独占且无回退）、M3（Reviewer 与 Developer 的 Agent 分离）、M5（enabled/未排除/ID 安全/`authorization_scope` 覆盖槽位）、M6（清单唯一来源且非空）以及 M9 的 effort 能力规则（非默认 effort 需 `VERIFIED` Agent）。`matches_constraints` 由「只比数量」改为同时比对 Controller CLI、developer 回退 key 序列与 reviewer 回退 key（增量 1 复审 P2-1）；权威 Registry 缺少 `excluded_providers` 时校验失败（P2-2）；约束集角色标签改为精确 pinning（P3-1）。Rust 单元测试由 21 增至 36，CLI 18 项与 exit-code 3 项不变，Python 34 项；隔离 smoke 中 `status.policy.reasons = []`、`validation = PASS`、`gate = DENY`、`start`/`resume` = `BLOCKED` 且 verified argv 为空。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-850945ff1d9540d1824931f4a6c0395f/release/agyflow`，SHA-256 为 `9cd8fe97627d0780ebb1b822decfc1a32ebfb1f367c08e5949e6a1243085cffa`；`MANIFEST.json` SHA-256 为 `c45fd57b2b79039ff77714ce508fa91ef474126478bfc09d82407ce38258b3ce`。日志位于 `target/slurm-3551505.log`。该增量不覆盖 M3 的模型家族分离（Registry 尚无 `family` 字段）、M8 的执行参数钳制、M10 的有效配置指纹绑定或任何 Runtime 行为。

作业 `3551672` 验证 4A-2 关闭前的注释措辞修正 revision `c97b047`：`d882056` 复审将「校验器边界」与「M6 要求」的措辞精度列为唯一 P3，本次把 `ExcludedProvider` 的示例改为「当前无对应模型的名字」，Schema §5 明确「校验器只保证存在且可寻址，内容覆盖由清单数据与审查保证，M6 要求不因此缩减」。代码与测试无行为变化（41/18/3/34 不变）。发布二进制 SHA-256 为 `0326eb00234637339dd1ba207a8931922ba8a03bb00df1a50dfb56bacea65d9d`，`MANIFEST.json` SHA-256 为 `319952002255de10fdb1c3fc5a79a989ec0f4e9e6ff34eee901652e119fb9d4e`，日志为 `target/slurm-3551672.log`。

作业 `3551652` 验证 `1d73ef0` 复审 P3 的收尾 revision `d882056`：排除条目的 Provider 文法接受 `.`（与 `has_provider` 的字符串比较对齐，`deepseek.ai/*` 不再「能匹配却无法解析」），provider 与 suffix 段复用 96 字节上限；Schema §5 与代码注释不再声称非空清单「必然命中」，改为「存在且可寻址」，并明确 M6 不保证覆盖全部应排除 Provider；reviewer 身份用例的注释说明 `matches_constraints` 与 `compatible` 各自的拒绝层，CLI suffix 负例补 `assert_ne!` 防呆。Rust 单元测试仍为 41 项，CLI 18 项与 exit-code 3 项不变，Python 34 项。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-e018e5fe689e42d0a526dc28c24cad06/release/agyflow`，SHA-256 为 `b731dbfc392741fb9696f7dc26879ffaa2ee69e40f1dc64e6c6f29d0a600c8c3`；`MANIFEST.json` SHA-256 为 `6526ddfc240c7fe0b8949e8803a166e40ab433d85f01ea6dc2f4a56c3a75a986`。日志位于 `target/slurm-3551652.log`。约束集未改动，冻结摘要仍为 `948fcf23…ea13`。

作业 `3551627` 验证 `b4a4c67` 复审残留项的修复 revision `1d73ef0`：排除条目的校验与匹配共用 `segments()` 归一化（`" / "` 分割后 `trim`），且每一段必须是内置 Agent 名、`safe_model_id` 或 `<provider>/*<suffix>` 形态，`"*"`、`"a/*/"`、零宽字符等「解析成功但永不命中」的形状在解析阶段被拒；`matches_constraints` 增补 reviewer 与回退 Agent 的身份等式，使同时替换两份内嵌文档的路径不再通过；两处 CLI 排除负例由「追加重复键」改为「替换原条目」，并断言 `registry = PASS` + `validation = FAIL`，从而真实验证清单被消费。Rust 单元测试 41 项，CLI 18 项与 exit-code 3 项不变，Python 34 项。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-4869b733d0694765b5f1388ffdc45cf5/release/agyflow`，SHA-256 为 `a28deb55b4b6b383c17e63ac7a7615851414a2da7538a6ef347e0d88708e5a67`；`MANIFEST.json` SHA-256 为 `7b9f9ba7c26c9ebda6a1929d3a4e2303f6ef63b3e5305af34735e1c515994549`。日志位于 `target/slurm-3551627.log`。约束集未改动，冻结摘要仍为 `948fcf23…ea13`。

首次提交（job `3551486`）在 Clippy 阶段因 `src/constraints.rs` 残留 `slot_ok` 引用而编译失败，未产生测试或产物；修正后 amend 为 `58c7a69` 并重新验证。

作业 `3551575` 验证 `58c7a69` 复审修复 revision `b4a4c67`：约束集 `[reviewer]` 新增 `agent = "codex"` 与 `fallback_agent = "agy"` 并要求二者不同，`reviewer_is_independent` 改为比对 Registry 模型 CLI 与该 pin，从而把 M3 的「回退 Agent 非 codex」纳入被摘要冻结的数据（约束集 840 字节，新冻结摘要 `948fcf23…ea13`，Schema §5 代码块与 TOML 同步逐字节一致）；`registry::parse` 拒绝空段排除条目，`models_valid` 通过 `exclusions_must_be_non_empty()` 消费约束集声明。Rust 单元测试增至 40，CLI 18 项与 exit-code 3 项不变，Python 34 项。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-470404cf7bff4993a42f9f449c53e7b8/release/agyflow`，SHA-256 为 `d82d7fcd44564ce3df4660958f6940c9b8262ce6d7ba59005c4da20a114a9f56`；`MANIFEST.json` SHA-256 为 `9b7765067686ab1e4e1bdd210058a175a7d131a7b5e6bd4edbf80e27b5691a49`。日志位于 `target/slurm-3551575.log`。行为收紧：不在内置 Agent 表（`agy`/`opencode`/`codex`）中的 CLI 现在会失败，而旧实现会把任意非 codex CLI 按「effort 等于默认值」放行；该收紧见于 `src/registry.rs` 与新增测试。

自硬化学法起，后续通过完整验证的 artifact 会原子发布 `MANIFEST.json`，记录 source revision、verifier hash、job ID、host triple、Python interpreter、Cargo.lock hash、binary hash 和完成的阶段。此前 artifact 没有 manifest，其 provenance 只能由日志与外部记录重建。

## V4.2 候选包与全局迁移

候选包通过 `agy-collab policy --policy-dir <绝对路径> --json` 返回 `version = 4.2`、`validation = PASS`、`runtime.binding = PASS`，候选指纹为 `12196272d529fe76d80ca0169493706747abede253f2ead7338bd8a2c7080ce0`。相对 `--policy-dir` 被拒绝并返回结构化 JSON 错误。

2026-12-08 执行全局迁移。迁移前 Runtime 活动租约 0、非终态任务 0、`oma_runtime.py` 未运行。只读检查使用 `mode=ro&immutable=1`；早期检查产生的 0 字节 `-wal`/`-shm` 已清理，`oma.db` 大小与 mtime 未变。备份位于 `~/.config/ai-collaboration-v4/backup-v40-20261208T055601Z/`，清单为同目录下 `MANIFEST.json`。迁移后活动策略为 `version = 4.2`、`validation = PASS`、`runtime.binding = PASS`，活动指纹为 `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2`。临时副本上的 `apply -> rollback` 已验证可恢复 V4.0 指纹 `9fe98b...`。

## R2 门禁与契约（迁移后主机只读验证）

```text
agy-collab policy   : version=4.2 validation=PASS binding=PASS
agy-collab gate     : decision=DENY
blockers            : RUNTIME_PROJECT_UNVERIFIED
                      RUNTIME_OWNERSHIP_UNVERIFIED
                      RUNTIME_SESSION_UNVERIFIED
                      RUNTIME_CONFORMANCE_UNVERIFIED
agy-collab contract : agy-collab.runtime-contract v1 UNIMPLEMENTED
```

`init` 已为当前仓库创建本地 `.agycollab/project.toml`（gitignored），因此门禁不再报告 `PROJECT_NOT_INITIALIZED`。未知角色 `R9_FINAL_AUDITOR` 返回 `ROLE_UNKNOWN` 与 `ROLE_NOT_AUTHORIZED`。候选策略与真实策略下的 `start --dry-run` 均返回 `BLOCKED`，`verified_launch_arguments` 为空。

`target/host-r1-smoke.log` 记录迁移前的 R1 主机只读复验。status 返回 0，权威策略当时识别为 4.0 并拒绝 V4.2 绑定。doctor 返回 2，该次日志记录的 OpenCode/Codex 版本为 v2.4.4 / 0.172.0；2026-12-08 的后续只读复核发现 OpenCode 已更新到 v2.4.5，超出代码审计基线 v2.4.4，因此 `doctor` 对 OpenCode 报 `UNVERIFIED`。Antigravity changelog 证据为 1.5.26、精确版本为 UNVERIFIED。start 与 resume dry-run 均返回 2 和空 argv。插件静态严格校验退出码为 0，仅有 generic icon note。

在该次冒烟前后，生产 OMA 数据库、Controller 锁和配额状态文件的 inode、大小、mtime 与 ctime 一致。冒烟未打开生产数据库或发起模型推理。该观察只覆盖测试窗口。
