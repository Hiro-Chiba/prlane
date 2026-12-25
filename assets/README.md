# Demo recording

Both READMEs show `assets/demo.gif`. Record it again with [VHS](https://github.com/charmbracelet/vhs) from the repository root:

```bash
cargo build --release --locked
vhs assets/demo.tape
```

The tape runs `prlane demo` in English with made-up data, without settings, a login, or the network, and in UTC. The command that starts it is not recorded, so nothing personal can be seen. It shows one cycle of 15 seconds: a review is answered, a pull request is approved, and another one is merged, which takes the big number from 99 to its next color.

The release workflow stops when `assets/demo.gif` is missing, because the READMEs would show a broken image.
