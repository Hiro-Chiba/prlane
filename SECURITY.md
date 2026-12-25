# Security

Please report a vulnerability in private, not in an issue. Open the [Security tab](https://github.com/Hiro-Chiba/prlane/security/advisories/new) and choose "Report a vulnerability". You will get an answer there, and credit in the advisory if you like.

Only the latest release gets fixes.

What matters most here:

- The GitHub token leaves memory in any way, such as in a file, a log, or the output.
- Text that others wrote, such as a title or a comment, controls the terminal or runs something.
- prlane changes anything on GitHub. It is only meant to read.
- The saved board can be read by other users of the same computer.
