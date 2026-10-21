# Documentation

| Directory | Contents |
| --- | --- |
| `architecture/` | Source ownership, runtime contracts, and migration records |
| `guides/` | Feature and testing guides |
| `operations/` | Development, release, and execution procedures |
| `plans/` | Proposals and implementation plans |
| `qa/` | Test matrices, design comparisons, and verification receipts |
| `research/` | Source research and feature evidence |
| `assets/` | Documentation data and reference assets |

Start with the [repository structure](architecture/repository_structure.md), [Rust map](architecture/__rust_structure.md), [test guide](guides/__rust_tests.md), or [cross-machine workflow](operations/cross_machine_development.md).

Release documentation lives in [the core ceremony](operations/__a7mc_core_ceremony.md), [update rehearsal](operations/__a7mc_update_e2e.md), and [production runbook](operations/__a7mc_production_runbook.md). Executable automation remains under `scripts/`.

Design comparisons live in the [slider report](qa/slider_design.md) and [settings report](qa/settings_design.md). Their dated results remain historical evidence.

The [Violence District research packet](research/violence_district/deep_research.md) starts with the [shared external contract](research/violence_district/external_contract.md), then links to the individual mechanics. Its retained local captures stay under `work/`.

User-facing exports stay under `outputs/`, including `outputs/visualizations/`. Scratch files and relocation receipts stay under `work/`. Retired implementations stay under `archive/`.
