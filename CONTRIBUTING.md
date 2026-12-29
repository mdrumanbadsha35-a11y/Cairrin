# Contributing to Cairrin

Thanks for wanting to help!

- **Something is wrong, or you have an idea:** [open an issue](https://github.com/mdrumanbadsha35-a11y/Cairrin/issues/new/choose).
- **A security problem:** never in public, see [SECURITY.md](SECURITY.md).
- **A change of your own:** for anything big, please open an issue first. Cairrin is a file explorer and nothing else: a dock, a
  desktop or widgets do not belong in it.

## Building

You need [Rust](https://rustup.rs) (stable) and the Visual Studio Build Tools with the "Desktop development with C++" workload.

```
cargo run --release -p rf-app --bin cairrin   # run it
cargo test -p rf-app -p rf-win -p rf-core     # the main tests
```

Try your change in a copy that leaves your own settings alone (PowerShell):

```
$env:RUSTYFILES_CONFIG_DIR = "$env:TEMP\cairrin-test"; $env:RUSTYFILES_MULTI_INSTANCE = "1"
cargo run -p rf-app --bin cairrin -- C:\some\folder
```

Many names in the code still say `rustyfiles`, from the program Cairrin is made from. They are left as they are on purpose.

## Pull requests

- One change each, and no reformatting: the code is not formatted with `cargo fmt`.
- Say what was wrong, what you changed, how you tried it and what you did not try. A picture helps for anything visible.
- Write commit titles as what changed for the person using it: "The tab menu has Open in terminal".

[AGENTS.md](AGENTS.md) has more about how the code is laid out.
