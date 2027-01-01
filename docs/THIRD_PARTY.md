# Third-party components

Android uses AndroidX/Media3/Room (Apache-2.0), Kotlin (Apache-2.0), OkHttp (Apache-2.0), and [NewPipeExtractor](https://github.com/TeamNewPipe/NewPipeExtractor) (GPL-3.0-or-later), including Rhino (MPL-2.0). Android's distributed combined application must comply with NewPipeExtractor's GPL license, including providing corresponding source when distributing outside personal use. Preserve dependency license notices when sharing builds. Upstream [NewPipe Android ProGuard rules](https://github.com/TeamNewPipe/NewPipe/blob/dev/app/proguard-rules.pro) document interpreted-mode Rhino compatibility on Android.

Windows uses [Slint](https://slint.dev/license/) under its applicable desktop royalty-free license, Rodio/CPAL (MIT/Apache-2.0), Symphonia (MPL-2.0), rusqlite (MIT, bundled SQLite is public domain), reqwest (MIT/Apache-2.0), and the other Rust dependencies recorded in `apps/windows/Cargo.lock`. The runtime helpers run as separate processes:

- [yt-dlp](https://github.com/yt-dlp/yt-dlp), upstream source Unlicense; standalone executables include other licensed dependencies. See the pinned release and its license notices.
- [QuickJS-NG](https://github.com/quickjs-ng/quickjs), MIT.

Runtime versions, official download URLs, sizes and SHA-256 digests are pinned in `apps/windows/tools-manifest.json`. Update this manifest and test metadata resolution before releasing updated helpers. No updater automatically executes code from arbitrary URLs.

Build tooling downloads Gradle, Android SDK from Google and optional Windows SDK NuGet packages from Microsoft. Those retain their respective vendor licenses and stay outside the distributed app package.

Google sign-in on Android uses AndroidX Credential Manager (Apache-2.0) and Google's GoogleID library under its applicable Google SDK terms. Web sign-in uses Google Identity Services hosted by Google; it loads only for sign-in. Token verification uses [jose](https://github.com/panva/jose) (MIT), pinned by `apps/web/package-lock.json`.

The web UI bundles Inter under SIL Open Font License (`apps/web/public/fonts/OFL.txt`). Landscape image sources are recorded in `apps/web/public/art/credits.json`; anime artwork was supplied by the user. No demo music recordings are bundled.
