# 架构

```mermaid
flowchart LR
    User[User] --> AgyFlow[Rust CLI]
    AgyFlow --> Config[Authoritative policy and registry]
    AgyFlow --> Identity[Local project identity]
    AgyFlow -. gated attachment .-> Antigravity[Official Antigravity Controller]
    Antigravity -. existing authority .-> OMA[OMA Runtime]
    OMA --> Workers[Workers and review evidence]
```

实线指 R1 已具备的直接绑定或 OMA 自有职责。原生会话与 Runtime 所有权的组合路径仍待验证。R1 的模块职责见 [实现报告](AGYCOLLAB_R1_IMPLEMENTATION_REPORT.md)，后续接口见 [路线图](AGYCOLLAB_ROADMAP_R1_R6.md)。
