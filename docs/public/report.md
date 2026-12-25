Records, on the Mac itself, where an app crashed. Nothing is sent.

```no_run
use rookery_report::{AppIdentity, install, user_folder};

let identity = AppIdentity {
    app: "gallery".into(),
    version: env!("CARGO_PKG_VERSION").into(),
};
if let Some(folder) = user_folder() {
    install(identity, folder);
}
```

Call `install` on the first line of the app. Each report has the version, the file and line of code, and the sequence of functions. The crash message is left out, because it can mention the name of one of the person's files. The last ten are kept, and `read_reports` returns all of them, from newest to oldest.

`catch_panic` runs a piece of code that may crash without taking the app down with it, such as opening a broken image, and returns `None` if it does. A crash inside it does not become a report.

```
use rookery_report::catch_panic;

assert_eq!(catch_panic(|| 2 + 2), Some(4));
```
