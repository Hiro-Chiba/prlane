# Recordings

Both READMEs show `assets/demo.gif` and `assets/narrow.gif`. Record them again with [VHS](https://github.com/charmbracelet/vhs), FFmpeg, and the FiraCode Nerd Font.

```bash
assets/record.sh
```

| Image | What it shows | Tapes |
| --- | --- | --- |
| `demo.gif` | Comments on a card, three cards that move, a repository that is excluded and included again, and a follow-up that is settled | `comments.tape`, then `lanes.tape` |
| `narrow.gif` | One lane at a time in a side pane, up to the rainbow at 500 merges | `narrow.tape` |

The tapes run `prlane demo` in English with made-up data, without settings, a login, or the network, and in UTC. The setup is not recorded, so nothing personal can be seen. It also gives the count of merges to begin with, which the typed command leaves out. The demo starts over after 15 seconds, so `lanes.tape` has to end before that.

The release workflow stops when one of the two is missing, because the READMEs would show a broken image.
