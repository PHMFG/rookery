Looks for a new version of the app on GitHub, downloads it, checks who signed it, swaps the `.app`, and opens the new version.

Each app provides the address, its own version, and the public key, plus the folder where the package keeps what it needs to remember.

```no_run
use std::ops::ControlFlow;
use std::time::SystemTime;

use rookery_update::{UpdateSettings, UpdateStage, Updater, Error, Trigger, UpdateCheck};

fn on_launch() -> Result<(), Error> {
    let settings = UpdateSettings {
        url: "https://github.com/owner/project",
        version: env!("CARGO_PKG_VERSION"),
        key: option_env!("CHAVE_DE_ATUALIZACAO").unwrap_or_default(),
    };
    let updater = Updater::new(&settings, "/path/to/app/update")?;
    let _page_that_was_open = updater.take_message()?;
    updater.remove_leftovers()?;

    if let UpdateCheck::New(release) = updater.find(Trigger::OnLaunch, SystemTime::now())? {
        println!("{}: {}", release.version(), release.release_notes());
        let downloaded = updater.download(&release, |stage| {
            if let UpdateStage::Downloading { received, total } = stage {
                println!("{received} of {total}");
            }
            ControlFlow::Continue(())
        })?;
        downloaded.swap()?.reopen("page:42")?;
    }
    Ok(())
}
```

Every function waits for the disk or the internet. Call them in the background, never on the thread that draws the screen. The package knows nothing about the interface.

## What the app does

| When | What to call |
| :- | :- |
| On launch | `take_message`, to go back to the previous page. Then `remove_leftovers` and `find(Trigger::OnLaunch, …)` |
| Every half hour, with the app open | `find(Trigger::Scheduled, …)`. The package only uses the internet if the last check was at least 23 hours ago |
| A click on "Later" | `postpone`. The notice does not come back until the next day on the person's clock |
| A click on "Update and reopen" | `download`, save what the person was writing, `swap`, `reopen`, and quit the app |

The release that `find` returns gives the version in `version`, what changed in `release_notes`, and how many bytes will be downloaded in `size`.

`reopen` only schedules the reopening. The new version opens when the current app quits, however it quits.

`find` answers `NoResponse` when there is no internet, and that is not an error. If it returns `Err`, log it for diagnosis and do not show it to the person. An `Err` from `download`, `swap`, or `reopen` appears on screen: the error text says what happened, and `next_step` says what to do next.

To cancel, return `ControlFlow::Break(())` from the progress callback. If the internet connection has stalled, canceling takes up to 10 seconds.

## What is checked

1. The manifest was signed with the app's key. Without that, nothing it says is used.
2. The version in the manifest is the one in the GitHub tag and is higher than the current one. An old version, even if signed, is refused.
3. The file has the size and the fingerprint that the manifest states.
4. The `.zip` has only one `.app`, with no path or link that leads outside it.
5. The new app has the same identifier as the current one and the announced version.
6. If the current app has an Apple signature, the new one must be intact and come from the same team.

Drafts and prereleases are ignored, both by the GitHub flag and by the number, such as `1.0.0-beta.1`.

## The swap

The new version is assembled in a hidden folder next to the app and written to disk. Then the two trade places in a single macOS operation. If the Mac shuts down partway, what is in the app's place is either the old version or the new one, whole. The old one is only deleted by `remove_leftovers`, on the next launch.

This only exists on APFS disks, the Mac default. On another format, the package refuses the swap and changes nothing.

## Prepare a release

Generate the key pair once, in a folder outside any repository:

```bash
cargo xtask key FOLDER
```

- The **private key** is protected by a password. Keep the key and the password in **two places**. If they are lost, installed apps no longer accept new versions.
- The **public key** goes into the app build. In the example above, it comes from the `CHAVE_DE_ATUALIZACAO` variable, so that it does not stay in the repository.

For each version, with the `.app` already signed and notarized by Apple:

```bash
cargo xtask sign Example.app FOLDER/atualizacao.key release-notes.md NEW_FOLDER
```

The command creates the `.zip`, the manifest `atualizacao.json`, and the signature `atualizacao.json.minisig`. Before signing, it opens the `.zip` with the same rules as the app.

The command uses two functions of this package, which also serve another publishing tool: `package` makes the `.zip`, and `describe` writes the manifest that will be signed. `Updater::for_app` points to an `.app` other than the one running, to test the swap.

Put the three files in the GitHub release, with the tag `v` plus the version, such as `v0.4.1`. While the manifest or the signature is missing, apps keep seeing the previous version. A published file is never replaced: if something went wrong, publish the next version.
