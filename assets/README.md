# Demo recordings

Both READMEs show `assets/demo.gif`. Record it with made-up data, so that no real pull request is visible:

```bash
prlane demo
```

It needs no login and no network, and repeats a cycle of 15 seconds: a review is answered, a pull request is approved, and another one is merged. Each merge also takes the big number to its next color. To begin with a number of your choice, use `prlane demo --merged 499`. For the Japanese screen, set `LANG=ja_JP.UTF-8`.

A window of 120 by 28 cells shows all four lanes. The release workflow stops when `assets/demo.gif` is missing, because the READMEs would show a broken image.
