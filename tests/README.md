# Tests

Every new feature needs a test that fails without it. Put the test where the
behaviour lives:

| What | Where | Run |
| --- | --- | --- |
| Packets, profiles and other public driver functions | [crates/tanto-driver/tests](../crates/tanto-driver/tests) | `cargo test --locked -p tanto-driver` |
| Private Rust functions | `mod tests` in the same source file | `cargo test --locked --workspace` |
| The app window, with a fake mouse | [qml](qml) | `tests/qml/run.sh` |
| Installing, upgrading and removing the packages | [packaging](packaging) | see the comment in each script |

Cargo finds Rust tests only inside their crate, so they are not in this folder.

GitHub runs the Rust and window tests for every pull request, on Fedora and Debian.
It builds and tests the packages when a pull request changes packaging files,
dependencies or the workflows, and for every release.

Tests never reach a real mouse. Try changes to what is sent to the mouse by hand,
and say so in the pull request.

## Window tests

Each `tst_*.qml` file covers one part of the window. A test starts with a new
window, clicks or types, and checks which settings were sent. [AppTest.qml](qml/AppTest.qml)
has the shared steps, and [Editor.qml](qml/support/Editor.qml) replaces the Rust
controller. Add a function there when you add one to the controller.

The built-in profile and the list of actions come from a generated file. If
`window_test_fixtures_are_current` fails, update the file and commit it:

```sh
UPDATE_FIXTURES=1 cargo test --locked -p tanto-gui window_test_fixtures
```
