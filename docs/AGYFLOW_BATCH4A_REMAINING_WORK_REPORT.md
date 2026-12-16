# Batch 4A 剩余工作报告

本报告收束 Batch 4A-3（配置与覆盖）并记录 4A-4（授权记录）的边界、未完成项与阻塞条件。结论先行：

```text
CONFIGURATION_AND_OVERRIDE_VALIDATED
AUTHORIZATION_RECORD_IMPLEMENTED_ROUND12_ACCEPTED
RUNTIME_INTEGRATION_BLOCKED
```

## 1. 4A 批次状态

| 子批次 | 内容 | 状态 | 代码 | Slurm |
|---|---|---|---|---|
| 4A-1 | Profile Schema、约束集、错误词表冻结 | CLOSED | `c11ef7a` | — |
| 4A-2 | Registry 与策略读取、Profile 结构解析 | CLOSED | `c97b047` | `3551672` |
| 4A-3.1 | Profile 文档解析、规范化指纹、`config validate` 结构阶段 | CLOSED（2 轮复审） | `608ec6b` | `3551919` |
| 4A-3.2 | resolver：合并、provenance、E1–E5、§7.2 谓词 | CLOSED（5 轮复审，0 P2） | `b8b0387` | `3552725` |
| 4A-3.3 | 命令层：`validate`/`show`/`explain`、四个 `list` | CLOSED（3 轮复审，0 P1/P2） | `5984036` + docs `c9c832a` | `3553349` |
| 4A-3.4 | CLI 覆盖、全局 `schema = 2`、项目选择、`doctor --profile`、3 个 P3 | **VERIFIED / ACCEPTED**（第二十二轮独立 Codex CLI 复审（`6c61003`/`7633e3e`/Slurm `3558666`）判 `ACCEPT`：0 个 P1、0 个 P2、0 个开放 P3，第二十一轮 P3 闭合；历史：A1 与第二至第二十一轮复审 `AMEND_REQUIRED`；三轮代码修复均完整 Slurm 验证，第四至第二十一轮仅 4A-4 文档与台账问题；第十一轮单路径 inode 拓扑提交 `22d4923`、第十二轮强制共享密封挂载域提交 `28f961a`、第十三轮递归私有挂载传播提交 `a74860d`、第十四轮写入方缺失目录终检前移提交 `38ce42c`，第十五轮隐藏暂存树+原子 rename 发布点/不确定结果恢复/B39 清理失败夹具提交 `21220f2`，第十六轮单级/多级缺失暂存、不确定结果恢复与崩溃原子发布前置条件及 B39 夹具提交 `225f727`，第十七轮恢复/完整性夹具边界与受信预期状态断言修订提交 `61d9e2f`，第十八轮一般恢复实际状态评估/台账措辞修订提交 `80d4cd3`，第十九轮 rename 直接效果表述与台账命名引用修订提交 `9d5bb1f`，第二十轮两处台账残留待审措辞修订提交 `fe2bdfc`，第二十一轮 role-routing 第十九轮裁决行/修复摘要与 roadmap 闭合状态修订并提交 `6c61003`，已由第二十二轮复审 `ACCEPT`） | `7633e3e`（第三轮实质修复 `205086c`） | `3558666`（旧 `3558606`/`3558527`/`3558170`） |
| 4A-4 | 授权记录格式、绑定矩阵、实施计划（含单路径 inode 拓扑与 B38(d3) bind-mount 别名反转锁序失败关闭） | **AgyFlow 侧步骤 1–5 已实现并验证，第十二轮复审 ACCEPT（Qwen4 Max 应用户指示于本对话执行，替代额度耗尽的 GPT-6.2）**：初始 Slurm `3561921`/`7983010`（104/50/3/36，binary `3612acab…f968`，manifest `859db744…a984`）；首轮复审修复 `3561980`/`58ac743`（105/50/3/37，binary `0c88fb27…ad68`，manifest `e3f7829b…3cca`）；第二轮修复 `3562051`/`33896f2`（105/51/3/37，binary `31302103…db0b`，manifest `69ee466d…2540`）；第三轮修复 `3562092`/`78e671d`（105/51/3/38，binary `3c69c026…12fd`，manifest `c24faea7…8c3d`）；第四轮修复 `3562134`/`59218df`（106/51/3/38，binary `9ac4e790…d15e`，manifest `e110afd4…33cf`）；第五轮修复 `3562180`/`839f940`（107/51/3/38，binary `751c4a9e…980a`，manifest `f859da29…a66f`）；第六轮修复 `3562255`/`f713afd`（110/51/3/39，binary `9e9941fa…3903`，manifest `ea6a7d08…311b`）；第七轮修复 `3562837`/`3dc4cc9`（114/51/3/42，binary `ffb43705…1b2f`，manifest `1dcd7636…c96e`）；第八轮修复 `3562843`/`619b99c`（115/51/3/44，binary `9639f6e5…eae8`，manifest `ee473f8e…5ec1`）；第九轮修复 `3562851`/`5d336d2`（118/52/3/45，binary `1fcc8c0f…dfd5`，manifest `6a98c697…ff24`）；第十轮修复 `3562858`/`8337e75`（119/54/3/46，binary `a9a94948…6143`，manifest `543883e0…1ca0`）；第十一轮复审 1 P2 + 6 P3 修复后 Slurm `3562991`/`00bd7af`（120/54/3/50，binary `a1da1283…92b7`，manifest `e19b0ec6…2c1a`）；第十二轮复审 ACCEPT（应用户指示由 Qwen4 Max 于本对话执行、替代额度耗尽的 GPT-6.2，0 P1/0 P2/0 阻断 P3，代码无改动），4A-4 实现复审闭合；Runtime v2 部分 BLOCKED，生产激活仍禁止 | `7983010`（实现） | `3561921` |
| 4B | Runtime 消费（契约 v2、dispatch 复核） | **隔离只读候选已获独立 Codex CLI 复审 `ACCEPT`（`CANDIDATE / ISOLATED_ONLY / NOT_ACTIVATED`）；生产契约 v2/激活仍 BLOCKED** | OMA 分支候选 `abc0c1f` | `3559389`（151/151）/ `3559390`（集成 PASS） |

4A-3.4 旧证据：`2e2fe6e`/`3558170` 为 89 项单元 + 42 项 CLI + 3 项 exit-code + 34 项 Python，binary `17eaaea7…30eb`，manifest `b72dd233…15dd`。独立 Codex CLI 首轮复审 A1 判 `AMEND_REQUIRED`（0 P1、4 P2、3 P3），修复轮完整 Slurm 为 `ca965bf`/`3558527`：91 项单元 + 46 项 CLI + 3 项 exit-code + 34 项 Python，binary `7e0e572b…64a5`，manifest `f392a763…e5dd`；第二轮独立复审仍判 `AMEND_REQUIRED`（0 P1、4 P2、4 P3），第二轮修复与测试收尾由 `e516657`/`3558606` 完整验证：91 项单元 + 47 项 CLI + 3 项 exit-code + 34 项 Python，binary `489ae82d…9306f`，manifest `9dcf7b4b…c82933`；第三轮独立复审仍判 `AMEND_REQUIRED`（0 P1；3 P2 + 3 P3），第三轮修复（`205086c`：Registry 检查结果复用、枚举前删除失败关闭、路径/负数 schema 负例、文档对齐、4A-4 归一化指纹与 B38）与 Clippy 收尾（`7633e3e`）由 `3558666` 完整验证：92 项单元 + 47 项 CLI + 3 项 exit-code + 34 项 Python，binary `e94baac3…ffa6`，manifest `45557c92…f047`；快速迭代为 `3558469`/`3558470`，格式/编译/夹具/Clippy 失败中间作业 `3558512`/`3558591`/`3558595`/`3558654` 如实保留；第四轮独立 Codex CLI 复审（`e3a9e3f`）仍判 `AMEND_REQUIRED`（0 P1；2 P2 均为 4A-4 文档：仅工作树不匹配候选的优先级 2 定义与 Runtime v2 单次一致快照；1 P3 测试计数已修），文档修订（`6a9884f`）后第五轮独立 Codex CLI 复审仍判 `AMEND_REQUIRED`（0 P1；2 P2 均为 4A-4 文档：请求/绑定工作树不一致缺少独立优先级 2 条件、撤销在最终检查后至派发提交前的同步窗口；1 P3 台账滞后已修），修复为 `d585e03`；第六轮独立 Codex CLI 复审（`d585e03`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；3 P2：目录路径本身替换未纳入同步且 B38(d) 承诺不可证明、缺失目录空快照与打不开即拒绝冲突、矩阵缺缺失目录基线；1 P3 选择报告状态滞后），修复为 `3dfdda8`。第七轮独立 Codex CLI 复审（`3dfdda8`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；2 P2：写入方先持上层父目录 `LOCK_EX` 后 Runtime 只锁新出现的下层目录造成交错绕过、`G_now` 有效目录替换“直接拒绝”与“回滚重试”规则冲突；1 P3：`DEVELOPMENT_STATE` 两行审查历史止于第五轮）。代码无改动，修复为 `761eaf9`；第八轮独立 Codex CLI 复审（`761eaf9`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；2 P2：默认根 `$XDG_CONFIG_HOME` 符号链接别名在事务中被重指向另一规范目录时旧目标复核仍通过且未定义固定目标语义或覆盖别名、跨父目录 rename 需双父目录锁但缺确定性取锁顺序可致反向 rename 死锁），已确认第七轮写入方先持锁交错、`G_now` 有效变动回滚/安全失败分类及台账 P3 闭合。修复为 `ea42146`；第九轮独立 Codex CLI 复审（`ea42146`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：跨父目录 rename 双父目录锁仍有移动父目录死锁，第三写入方可只锁 `/cfg` 重命名 `/cfg/a` 到 `/cfg/z` 与正在分别获取两个移动父目录锁的写入方形成循环等待，B38(d1) 误写“前缀目录在祖先之前”且夸大授权路径外父目录必与 Runtime 锁重叠；1 P3：B40 需限定独立别名父目录）。已确认默认根固定与 B38 关键语义。本轮文档修订（写入方预计算所有受影响父目录完整祖先链并集、阻塞前确定 `LOCK_EX`/`LOCK_SH` 模式、按规范绝对路径原始字节字典序一次性取锁并在锁后 `O_NOFOLLOW` 复核路径 inode、有效变化释放重试/安全失败关闭、移动父目录交错不形成循环等待、仅授权路径上的父目录/祖先保证与 Runtime 锁集合重叠、修正 B38(d1) 为“祖先目录在其后代之前”、B40/§3/§9.1.1 限定独立别名父目录）提交为 `81a8bda`；第十轮独立 Codex CLI 复审（`81a8bda`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：移动父目录死锁仍可在旧 inode 计划窗口发生——写入方在取得共同祖先锁前观察到 `/cfg/a`=A、`/cfg/b`=B，第三写入方持 `/cfg` `LOCK_EX` 将 `/cfg/a` 移到 `/cfg/z` 后释放，写入方按旧计划直接对已打开 A 阻塞等待 B，另一写入方按新路径先锁 B 再等待 A，均未到达最终复核；2 P3：§3 打开规则缺独立别名父目录限定、4B 第四轮状态与台账不一致）。已确认第九轮 B38(d1)“祖先目录在其后代之前”与路径外父目录重叠修正、B40/§9.1.1 独立别名父目录限定及 B39/Runtime 固定根闭合。修复提交 `a957b85`（规范 §3 打开规则补齐独立别名父目录限定；§9.1.1 写入方预先固定含每目录预期 device/inode 的锁计划，自 `/` 向下逐分量经已持锁且已核验父目录 fd 以 `O_NOFOLLOW` 重新打开核对 inode/普通目录后才允许对分量阻塞取锁，取锁前任何路径/父目录变化必须在阻塞于该分量或更下层锁前释放全部已取锁并重算重试，多级缺失新建目录同样经已锁父目录打开核验后取 `LOCK_EX`，保留最终复核；跨父目录 rename 明确移动先于共同祖先锁/旧 inode 计划交错时重开不符即释放重试、持锁后移动因祖先锁冲突阻塞；B38(d1) 同步；4B 状态另由 `52b2965` 按第四轮复审与 Slurm `3558833`/`3558834` 证据对齐），待第十一轮独立重审。第十一轮独立 Codex CLI 复审（`730c54c`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：bind-mount 别名可反转 inode 锁序——`/cfg/a`=A、`/cfg/b`=B、`/cfg/b/auth` 为 A 的 bind mount，跨父目录写入方先锁 A 等 B，Runtime 经 `/cfg/b/auth` 先锁 B 等 A，拓扑稳定且 `O_NOFOLLOW`/路径核验均通过；已确认第十轮移动父目录旧 inode 计划交错闭合、§3 别名限定与 B40 闭合；1 P3 要求 4B 台账记录第五轮及新候选证据）。第十一轮修复提交 `22d4923` 在 §3/§9.1.1 增加单路径 inode 拓扑强制校验（挂载项 `root == /`、同一超级块不得多个挂载项、计划/路径不得重复 `(st_dev,st_ino,mount_id)`，挂载身份纳入 `G_snap` 与最终复核，违规/不可读失败关闭为 `ROUTE_UNAUTHORIZED`）并新增 B38(d3)，4B 台账由 `f8dced1` 对齐。第十二轮独立 Codex CLI 复审（`f8dced1`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：原 bind mount 已在稳定共享命名空间拒绝，但不同挂载命名空间/有效根视图仍可反转锁序且预检后注入挂载可重建循环，要求强制共享挂载命名空间与有效根、拓扑保持至释放锁并扩展 B38；1 P3：`VALIDATION_EVIDENCE` 缺 Track B 第五轮结论与作业 `3559017`/`3559019`/`3559024`/`3559026`、CLI 覆盖与 Profile 选择报告仍称第十一轮待复审；已确认 4A-3.4 代码无阻塞缺陷）。本轮文档修订在 §3/§9.1.1 增加强制共享密封挂载域（可信启动描述符固定挂载命名空间 nsfs 身份与有效根，专用私有命名空间禁用 `CAP_SYS_ADMIN`/`CAP_SYS_CHROOT`、`no_new_privs` 与 seccomp/LSM 禁止挂载/卸载/移动绑定/根切换/命名空间创建，拓扑自域创建至全部锁释放不可变；首次阻塞取锁前、每次重试与最终复核核对域/根/密封失败关闭；域内保留单路径 inode 拓扑；`G_snap`/写方复核纳入域/根/mount 身份，`G_now` 域/密封/挂载变化 → 唯一 `ROUTE_UNAUTHORIZED`；边界不宣称普通文件/overlay backing 无别名，overlay/union/FUSE/远程或无法验证共享域失败关闭），B38(d3) 扩展 `(d3-i)`/`(d3-ii)`/`(d3-iii)` 与夹具断言，并补齐台账，提交 `28f961a`。第十三轮独立 Codex CLI 复审（`28f961a`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：域内嵌套 slave mount 可在预检后接收域外上游 master 挂载事件并在原锁定路径注入子树挂载/别名，命名空间身份/有效根/参与者限制均不变，要求可信启动上下文接纳参与者前递归设为 private、从传播元数据验证并失败关闭，新增 B38 `(d3-iv)`；2 P3：B38(d3) 全部夹具阻塞前失败关闭与真实 mount 被有效密封拒绝仅操作失败且合规请求可继续的分类不一致、最终复核密封/挂载不一致立即唯一 `ROUTE_UNAUTHORIZED` 与步骤 1 任何 `G_now` 变化均重试冲突、`DEVELOPMENT_STATE` 4A-4 行/roadmap/Profile 选择报告计数滞后；已确认 4A-3.4 代码无阻塞缺陷）。本轮文档修订（§3/§9.1.1 递归私有挂载树与传播元数据校验、`G_snap`/`G_now` 传播状态、B38 `(d3-iv)` 与夹具/事务分类统一、台账计数补齐），提交 `a74860d`。第十四轮独立 Codex CLI 复审（`a74860d`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：写入方多级缺失目录流程在取得完整锁集前先创建目录、最终复核在后，导致先创建 `agyflow/authorizations/` 后最终传播元数据读取失败却遗留新路径，与规范失败不执行变更冲突；要求在任何新路径分量发布前先成功完成最终复核并新增 B38/B39 夹具断言目标路径不变；已确认第十三轮挂载传播注入、夹具/事务结果分类与台账 P3 全部闭合及 4A-3.4 代码无阻塞缺陷）。本轮文档修订（写入方最终复核前移至现存祖先锁后、创建首个缺失目录之前，失败释放锁且目标路径不变；创建/打开/锁定失败逆序清理本轮新建空目录；完整锁集后路径/锁/目标复核区分重试与失败清理；B39 新增最终元数据读取失败与中途创建失败清理夹具，B38 引用；台账补齐），提交 `38ce42c`。第十五轮独立 Codex CLI 复审（`38ce42c`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：回滚失败可遗留部分路径——逐级创建并 fsync 新目录后若后续打开/核验失败且删除返回 `EIO`，虽不写记录仍留下已发布 `agyflow/`，要求定义保持不完整路径不进入目标的发布点、规定不确定文件系统结果恢复并新增 B39 清理失败用例；1 P3：矩阵 §D 第十四轮修复行与验证证据漏记修复提交 `38ce42c`；已确认第十四轮排程与夹具、第十三轮传播注入/结果分类闭合且无代码阻塞缺陷）。本轮文档修订（隐藏暂存树 + 单次原子不覆盖 `renameat2` 发布点：仅在已锁最近存在父目录 `P` 下构建非目标隐藏暂存树与完整缺失目录链/目标记录，逐级核验/锁定/fsync，发布前复核通过后一次原子 rename 完整树到首个缺失分量，目标路径永无部分树；发布前失败/清理失败目标路径不变仅可残留隐藏暂存项且加载器忽略；rename 失败或发布后 `fsync(Pfd)` 不确定结果按完整旧状态或完整新树恢复并失败关闭；B39 增加注入清理 `EIO`/rename 失败或目标存在/`fsync` `EIO` 夹具；补齐 `38ce42c` 与台账），提交 `21220f2`。第十六轮独立 Codex CLI 复审（`21220f2`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；3 P2 + 1 P3：P2（1）单分量发布语义歧义——仅对多级缺失要求暂存而 B39 已对单级要求，要求任何目标分量缺失都必须暂存并显式测试单分量且发布时记录已就绪；（2）不确定恢复部分闭合——creator bullet/B39 仍承诺 rename 失败目标不变，要求目标不变仅限明确拒绝（`EEXIST`/不支持原子不覆盖），新增发布实际生效但报错的不确定用例，rename 不确定与父 fsync `EIO` 均须完整协议恢复；（3）崩溃恢复缺存储契约——要求文件系统崩溃原子 rename 与 fsync 持久化前置条件、不可证明失败关闭，并将崩溃恢复与注入 fsync 错误分开覆盖；P3：矩阵第十四轮 verdict 行仍称第十五轮待审，要求后续台账补记 `21220f2`；已确认第十五轮回滚/清理失败夹具与 `38ce42c` 引用闭合、无 4A-3.4 代码阻塞缺陷）。本轮文档修订（§3 新增崩溃原子发布前置条件（受信部署描述符验证崩溃原子不覆盖目录 rename 与目录 fsync 持久化顺序，不可证明提前失败关闭）；§9.1.1/矩阵 B38/B39 任何目标分量缺失（单级/多级）均强制隐藏暂存树且单级记录发布前已就绪；区分明确拒绝（目标不变）与不确定结果（不确认/不盲目回滚/失败关闭，rename 不确定及父 fsync `EIO` 均重走完整协议并可能见完整新树）；B39 新增单级 `authorizations/`+记录发布、声明/不确定 rename、独立崩溃/重启恢复夹具与前置条件不可证明失败关闭；补齐 `21220f2` 与台账）已由第十七轮复审，提交 `225f727`。第十七轮独立 Codex CLI 复审（`225f727`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；2 P2 + 0 P3：第 16 轮 P2(1) 单级/多级暂存与 P3 台账闭合；2 个 P2 为第 16 轮 P2(2)/P2(3) 部分闭合：（1）writer rule/B39 仍无条件要求发布实际生效报错时恢复必须看到完整新树，忽略父 `fsync(P)` 未持久前崩溃可恢复完整旧状态及合规写入方可在恢复取锁前改变目标；要求仅对无崩溃且无并发变更的活体夹具强制新树，一般恢复在锁下评估实际完整状态；（2）目标部分/混合状态断言不可测——失败多级发布后存活 `agyflow/` 而无 `authorizations/` 与合法单级缺失外观相同，重启协议无可信预期状态区分；要求明确 Runtime 检查证据并在 B39 覆盖，或将失败关闭限于可观察违规并把完整性作为夹具级受信预期状态断言；无 4A-3.4 代码阻塞缺陷）。本轮文档修订（§3 补充父 `fsync(P)` 未持久前崩溃允许完整旧状态或完整新树、持久化后才必须新树；明确完整性为受信存储前置条件与崩溃夹具受信预期状态断言而非 Runtime 从尾目录缺失推断；§9.1.1/矩阵 B38/B39 将强制见完整新树限定为发布实际生效报错且进程未崩溃、恢复取锁前无合规写入方改变目标的无并发变更活体夹具，一般恢复（含崩溃/并发变更）在锁下评估实际完整状态；Runtime 失败关闭限于可观察违规（I/O、前置条件无法证明或明确报告违反、类型/域/密封/拓扑/记录校验等），合法单级缺失按正常空快照处理；B39 崩溃夹具使用受信预期状态 oracle 覆盖父 fsync 前/持久化后时点并断言绝无部分树；补齐 `225f727` 与台账），提交 `61d9e2f`。第十八轮独立 Codex CLI 复审（`61d9e2f`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2 + 1 P3：第 17 轮 P2(2) 闭合；第 17 轮 P2(1) 部分闭合——§3、writer rule 与 B39 已按无崩溃/无并发变更活体夹具限定强制新树，但 creator bullet 与 B38(d1) 仍将一般恢复限制为原完整旧状态或预期完整新树，合规写入方可在恢复取锁前替换记录产生二者之外的合法记录集，要求二者改为锁下评估实际状态且精确旧/新比较仅用于崩溃夹具 oracle；P3：CLI 覆盖报告范围仍称第四至第十六轮、剩余工作报告/验证证据历史仍称待第十七轮、规范头缺 `225f727`/计数/链接；无 4A-3.4 代码阻塞缺陷）。本轮文档修订（creator bullet 与 B38(d1) 改为在锁下评估实际观察到的完整状态，可为原完整旧状态、原完整新树或恢复取锁前已有合规写入方变更后的其他合法完整记录集，不强制假设必然新树；精确原旧状态/预期完整新树比较仅保留于 B39 崩溃夹具受信预期状态 oracle；修正 CLI 报告审查范围与历史状态、规范头补 `225f727`/计数/详细台账链接；补齐 `61d9e2f` 与台账），提交 `80d4cd3`。第十九轮独立 Codex CLI 复审（`80d4cd3`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2 + 1 P3：第 18 轮 P2 部分闭合——creator bullet 与 B38(d1) 已按锁下实际状态评估，但 B39 与 writer rule 仍保留未限定“目标最终状态仅可为原完整旧状态或预期完整新树”的表述，期间合规记录替换会违反该断言，要求将二者限定为单次 rename 的直接效果（无后续合规变更时）并保留崩溃夹具 oracle 精确比较与无崩溃/无变更活体夹具完整新树期望；P3 部分闭合——CLI 报告范围已到十八轮、详细历史已标 `225f727` 已复审、规范头含提交/计数/链接，但剩余工作状态行裁决范围止于十七轮、roadmap 仍先重复旧/新恢复简写、role-routing 历史行用“见下/见上”位置引用；要求扩展范围、统一实际状态规则并按轮次命名引用；无 4A-3.4 代码阻塞缺陷）。本轮文档修订（§9.1.1 writer rule 与矩阵 B39 将“目标最终状态仅可为完整旧状态或完整新树”限定为单次 rename 的直接效果（在无后续合规写入方变更时），明确不限制恢复取锁前合规写入方对记录集作出其他合法完整变更，精确原旧/预期新树比较仅保留于 B39 崩溃夹具受信预期状态 oracle，保留无崩溃/无变更活体生效报错夹具须见完整新树；剩余工作状态行裁决范围扩展至第十八轮；roadmap 统一为锁下实际状态评估表述；role-routing 历史行改为按轮次命名引用；补齐 `80d4cd3` 与台账），提交 `9d5bb1f`。第二十轮独立 Codex CLI 复审（`9d5bb1f`/`7633e3e`/Slurm `3558666`）判 `AMEND_REQUIRED`（0 P1；0 P2 + 1 P3：第 19 轮 P2 及剩余第 18 轮 P2 闭合；第 19 轮 P3 部分闭合——role-routing `80d4cd3` 修复行同述待第十九轮与已由第十九轮复审、`DEVELOPMENT_STATE` 当前独立审查行先称第十八轮修订待第十九轮复审与批准后记录第十九轮完成裁决，要求两处改记第十九轮已完成，仅将待审状态留给第十九轮修订与第二十轮复审；无 4A-3.4 代码阻塞缺陷或 4A-4 技术设计阻塞）。本轮文档修订（role-routing `80d4cd3` 修复行仅记已由第十九轮复审；`DEVELOPMENT_STATE` 当前独立审查行将第十八轮修订记为已由第十九轮复审、第十九轮修订记为已由第二十轮复审；统一九份台账记录第二十轮裁决与修复，补齐 `9d5bb1f`），提交 `fe2bdfc`；第二十一轮独立 Codex CLI 复审（`fe2bdfc`/`7633e3e`/Slurm `3558666`）判 `AMEND_REQUIRED`（0 P1；0 P2 + 1 P3：第 20 轮 P3 部分闭合——两处指正已落地，role-routing `80d4cd3` 修复行、`DEVELOPMENT_STATE` 当前独立审查行及 binding matrix 第十九轮裁决行均记已完成相应复审，但 role-routing 第十九轮裁决行仍以 `待第二十轮复审` 结尾、第二十轮修复摘要仍称第十九轮修订待第二十轮复审与批准，roadmap 第二十轮计数缺前轮发现闭合状态；要求改记第二十轮复审完成、仅第二十一轮修订待第二十二轮复审，并在 roadmap 补闭合状态或链接；无 4A-3.4 代码阻塞缺陷或 4A-4 技术设计阻塞）。本轮文档修订（role-routing 第十九轮裁决行改记已由第二十轮复审，第二十轮修复摘要改记第十九轮修订已由第二十轮复审，roadmap 补第二十轮闭合状态与绑定矩阵链接；统一九份台账记录第二十一轮裁决、修复与待第二十二轮复审，补齐 `fe2bdfc`）待第二十二轮独立复审。

## 2. 4A-3.4 交付内容

| 能力 | 结果 |
|---|---|
| `--role-model` / `--role-effort` / `--dry-run` | `config validate`、`config show`、`config explain` 接受；授权命令拒绝 |
| 覆盖语义 | 逐字段；不整文档替换；不改变 Profile 指纹；改变 `origin`、`effective_fingerprint` 与 `provenance` 获胜者 |
| 强制约束 | E1–E5 与 M1–M10 在最终值上重新求值；不自动纠正 |
| 全局 `schema = 2` | `[profiles]`：`dir`、`default`、`project_selection`、`allowed`、`require_project_fingerprint` |
| 项目选择 | `.agyflow/profile.toml`，dirfd + `O_NOFOLLOW`，指纹固定，`DENY` 默认 |
| 门禁 | `PROFILE_UNBOUND` / `PROFILE_NOT_AUTHORIZED` / `PROFILE_OVERRIDE_NOT_ALLOWED`；未选择时 `blockers` 不变 |
| 诊断 | `doctor --profile` 三键 opt-in；`profiles list` 真实 `selected` / `allowed_for_project` |
| 关闭的 3 个 P3 | `agents.<cli>` 分支单测、`binding_source` provenance、`RESOLVE`/越界下标断言 |
| A1 修复轮 | `checked_profile` 缓存复用；全局配置/Profile 分量 `NOFOLLOW`；无覆盖基线 provenance 与原始声明归因；闩锁先于选择 I/O；Clap 文本/JSON 脱敏；全局配置错误与门禁/doctor 强断言 |
| 第二轮修复轮 | `profiles_report` 选中行复用缓存；自定义 Profile 目录原始路径分量校验；非 UTF-8 映射 `PROFILE_SCHEMA_INVALID`；闩锁先于覆盖解析；前任 `5984036` 原始 stdout 夹具；4A-4 最终绑定 M1–M10、Runtime v2 全记录集复核/唯一 reason、共享 `worktree_id`、删除与 `REVOKED` 区分 |
| 第三轮修复轮 | `Policy.checked_registry` 被解析/列表/模型列表复用；`profiles_report` 选中 Profile 枚举前删除失败关闭；中间 `/./` 与 `schema = -1` 负例；全局配置/doctor 文档对齐；4A-4 归一化指纹 `F(E_rec, A_req)` 与 B38 贡献记录存在性/`id`/`sha256` 绑定 |

对应报告：[覆盖验证](AGYFLOW_CLI_OVERRIDE_VALIDATION_REPORT.md)、[选择验证](AGYFLOW_PROFILE_SELECTION_VALIDATION_REPORT.md)。

## 3. 4A-4 交付内容（设计 + AgyFlow 侧实现）

| 文件 | 内容 |
|---|---|
| [授权记录规范](AGYFLOW_AUTHORIZATION_RECORD_SPEC.md) | 形态选择（B：独立 `authorizations/*.toml`）、字段与语法、逐槽位谓词、不可放宽的强制约束、撤销/到期、TOCTOU、信封、追加码提议、黄金向量计划、实施步骤 |
| [绑定验证矩阵](AGYFLOW_AUTHORIZATION_BINDING_VALIDATION_MATRIX.md) | 33 条已落地前置 + 37 条记录绑定断言 + 缺口表 |

设计要点：

- 记录只替换「主模型与 `ROUTING.yaml` 等值」这一层，**不替换**回退链（M4）、强制 effort（M2）与 Agent/Registry 等式（M5），也不替换 Registry 授权层。
- 逐槽位判定：未覆盖的槽位主模型仍必须与 `ROUTING` 等值。
- 记录绑定 Profile / 策略 / 约束集指纹、`project_id`、可选 `worktree_id`、有效期（≤90 天）与撤销列表。
- 记录的授权判定影响 `effective_fingerprint`（`authorization` 是 `E` 字段）；记录 `id`/`sha256` 不进入 `E`，只由信封唯一 `authorization_record` 绑定；不产生 Runtime 绑定，`gate` 仍为 `DENY`。
- 记录无签名：对用户配置目录的写权限等价于授权能力，这是已声明的信任边界。
- 七个追加诊断码（`INVALID > DUPLICATE > AMBIGUOUS > REVOKED > NOT_YET_VALID > EXPIRED > MISMATCH`）需批准后才能实现，且不加入 Runtime v1 词表。

## 4. 需要批准的决策

| # | 决策 | 影响 | 不批准的后果 |
|---|---|---|---|
| 1 | 采用方案 B（独立授权记录文件） | AgyFlow 侧新增只读输入面 | 继续使用「Profile 必须复述 ROUTING」 |
| 2 | 追加七个 `AUTHORIZATION_RECORD_*` 错误码到 Schema §8.1 | 词表 append-only；Runtime v1 门禁仍折叠为 `PROFILE_NOT_AUTHORIZED`，Runtime v2 映射单列 | 记录失败只能折叠为 `PROFILE_NOT_AUTHORIZED`，明细不可区分 |
| 3 | 记录目录位置与 `[authorizations] dir` 是否允许配置 | 新增 schema 2 段 | 使用固定默认目录 |
| 4 | 有效期上限 90 天与复审节奏挂钩 | 流程约束 | 记录可长期有效 |
| 5 | 允许记录覆盖槽位为 Profile 偏离槽位的超集 | 复审复杂度 | 必须最小化 `roles` |

实际创建记录文件与修改授权入口属于**独立批准项**，本批次未做。

## 5. 阻塞项

| 项 | 阻塞原因 | 解除条件 |
|---|---|---|
| Runtime 绑定（`PROFILE_UNBOUND` 消失） | 契约 v2 未定义 `effective_config_fingerprint` 回显与逐角色回显 | 4B + 独立复审 + `allow_oma_patch` |
| 记录在 dispatch 时复核 | Runtime 事务内无记录校验 | 契约 v2 |
| 端到端 Profile 生效 | C1–C10 前置条件全未满足 | 4B 全部前置 |
| 活动策略迁移（`R2_ARCHITECT effort: high`） | 需单独迁移授权 | 迁移计划 + 备份 + 复审 |
| 真实 Runtime 切片 | 需要 `allow_oma_patch` 或维护者分支 | 维护者决定 |

## 6. 未完成项（明确不在本批次）

1. ~~授权记录实现（`src/authorization.rs`）、谓词改造、信封 `authorization_record`~~（已完成，待独立复审）。
2. ~~跨语言黄金向量夹具（AUTH-GV-1…6）~~（AUTH-GV-1…5 已由 Rust/Python 双实现验证；AUTH-GV-6 Runtime v2 部分仍 BLOCKED）。
3. `config authorize show`（本批次按规范 §14.2 不实现，仅信封回显）。
4. Profile 迁移工具的实盘验证（`policy migrate` 已有 Python 层测试，未对接 Profile）。
5. Runtime 契约 v2 的所有 A+R 行（CFG-RT-02…06）仍 BLOCKED。

## 7. 不变量

以下不变量在本批次结束时仍成立，且不得被后续增量静默改变：

| 不变量 | 当前证据 |
|---|---|
| 无第二个 Runtime / 无第二套 Policy Engine | 只读消费策略与 Registry；无写入路径 |
| 无 OMA 源码修改 | `git status` 仅本仓库；无 `src/oma/` 变更 |
| 无 Runtime 状态写入 | 所有用例在隔离 fixture；`oma_cli.py status` 从未调用 |
| `gate` 恒 `DENY`、`start`/`resume` 恒 `BLOCKED` | 既有测试与新增测试 |
| `--dry-run` 不产生副作用 | 覆盖闩锁测试断言无 `effective`、无 argv |
| `binding` 恒 `NOT_BOUND` | 所有信封断言 |
| 错误码只来自冻结词表 | §8.1；本批次零新增 |
| JSON 键 append-only | 既有键与退出码不变 |
| 生产配置未被触碰 | 无 `$HOME/.config/agyflow` 目录；未创建 |

## 8. 建议的下一步

1. **已完成**：独立 Codex CLI 第二十二轮复审（`6c61003`/`7633e3e`/Slurm `3558666`）判 `ACCEPT`（0 个 P1、0 个 P2、0 个开放 P3；第二十一轮 P3 闭合），4A-3.4 实现与 4A-4 设计通过。独立 OMA 隔离只读切片（`553eed0` 后第四轮独立 Codex CLI 复审判 `AMEND_REQUIRED`：0 P1、3 P2 + 1 P3；修复提交 `28b5357ba8416bb3eae32d99e638df06d5dc59f7` 已通过 Slurm 隔离测试 `3558833` 81/81 与跨仓库只读集成 `3558834` PASS；第五轮独立 Codex CLI 复审（`28b5357`）仍判 `AMEND_REQUIRED`（0 P1；4 P2：路由 AST 未校验模块加载即求值的函数默认值/注解表达式、回退表接受 Runtime 不可解析的 list/tuple、Git status 可触发仓库 clean/process filter 且 partial clone 可懒惰抓取写对象；已确认第四轮证据绑定闭合与 P3 有界 cat-file/文档闭合），修复提交 `aee8bb0fada240b5712cc2be41e344dcfe29c5f3`（Slurm 测试 `3559017` 92/92、集成 `3559019` PASS）与 `186df95e4c4e56f3449f17313b9c707196ebebeb`（增加 worktree/include 配置过滤器拒绝；Slurm 测试 `3559024` 94/94、集成 `3559026` PASS）；第六轮独立 Codex CLI 复审（`186df95`）仍判 `AMEND_REQUIRED`（0 P1；2 P2：模块加载装饰器/注解绑定未校验、Git 预检与 status 分离窗口及子模块下降；2 P3），修复 `e27bc9e4b8dac6c266c4f42f1ab160ae656b71ab`（Slurm 测试 `3559143` 108/108、集成 `3559145` PASS）；第七轮独立复审（`e27bc9e`）仍判 `AMEND_REQUIRED`（0 P1；3 P2：注解下标/联合有效性与 1,200 项联合递归、额外模块加载缺口（未哈希字面量/辅助函数参数遮蔽/过早 `Route` 调用/延迟 future 导入/重复参数）、worktree 可执行位变化未被观察与捕获；1 P3：gitlink 回归需置于有效路径），修复 `c7f149f476a920e26b427aac27190be925512040`（Slurm 测试 `3559293` 135/135、集成 `3559294` PASS）；第八轮独立复审（`c7f149f`）仍判 `AMEND_REQUIRED`（0 P1；3 P2：参数化别名重下标、类型参数/dunder 重绑定与源码编码编译、观察与捕获间模式变化；2 P3：gitlink 回归闭合、文档需反映注解/编译规则并补 `cat-file -s`），修复 `abc0c1f14bd59030ad6515ed5afbb642e2ec64e1`（Slurm 测试 `3559389` 151/151、集成 `3559390` PASS，evidence `int-evidence-3559390.json` SHA-256 `f4d25d78…1ea1`）；第九轮独立 Codex CLI 复审（`abc0c1f`）判 **`ACCEPT`**（全部 P2/P3 闭合，保持 `CANDIDATE / ISOLATED_ONLY / NOT_ACTIVATED`，生产激活仍禁止）。**工作区子代理额度已阻断，不得视为已复审。**
2. **已完成**：第二十二轮 `ACCEPT` 批准方案 B、全局前置条件/单记录贡献与 §11 七个追加诊断码。
3. **已完成 AgyFlow 侧步骤 1–5**：授权记录（`src/authorization.rs`）、最终有效绑定谓词/信封、七码、黄金向量与 Python 校验器已实现并由 Slurm `3561921`/`7983010` 验证；待独立 Codex CLI 复审，仍保持 `gate = DENY`，不创建生产记录、不改授权入口。
4. 4A-4 批准与实现后，在另行授权生产消费/激活前推进 4B：契约 v2、dispatch 复核、conformance 逐角色 `MATCH`/`DRIFT`；当前隔离只读候选 `abc0c1f` 仅为 `CANDIDATE / ISOLATED_ONLY / NOT_ACTIVATED`，不得激活。
