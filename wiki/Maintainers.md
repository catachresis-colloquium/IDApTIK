<!-- berrywiki
id: 019c1000-0000-7000-8000-000000000003
parent: null
position: 2
kind: page
tags:
  - idaptik
archived: false
-->
# Platform Maintainers

Toolchains pinned in `mise.toml` + `rust-toolchain.toml`; `just doctor` checks the machine. No JavaScript runtime/npm. A2ML is retired; `.deed` only. Workflow jobs should carry `timeout-minutes`. Test-profile relay (MIX_ENV=test, fixed secret, guest join) must stay loopback-only; secure remote hosting is a separate profile (issue #211).
