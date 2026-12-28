# TaigaRS by a2z453

A Windows x64 anime tracker with a customizable home screen, episode history, AniList sync, seasonal discovery, Hayase shortcuts and optional public profiles.

[Download 2.0.0](https://github.com/a2z453/taiga-rs/releases/latest/download/TaigaRS-Windows-x64.zip) · [Website](https://taigars.a2z453.chatgpt.site) · [Following](https://taigars.a2z453.chatgpt.site/feed)

## First launch

1. Extract the entire ZIP and run TaigaRS.exe. This beta is unsigned. Compare the ZIP's SHA-256 with the release notes.
2. Open Settings → Services and enter your public AniList username. Choose **Synchronize now** to load your list.
3. For Hayase, install it separately and launch it once. Pick Hayase from the player menu on Home. Open a series with an AniList ID and select your episode in Hayase. Update progress manually after watching.

## Share a profile

Choose what visitors can see in Profile. Open **Share profile → Export for web**, then **Manage online**. Sign in with ChatGPT, select the exported file, review the preview and publish. Send your link to a friend. They can view it without an account or sign in to follow and read your updates.

The public page is a snapshot. Publish another export to update the same link. Making your desktop profile private blocks new exports. To take down a published profile and its posts, unpublish on the website. Never upload a full backup or share your tokens. Local images, music files, private notes and your full library are excluded from profile exports. Review free text for personal details.

## Build on Windows

Install stable Rust (MSVC), Visual Studio C++ Build Tools and the Windows SDK. Run `cargo build --release --locked` and `cargo test --release --locked`. The executable is `target/release/taiga-rs.exe`.

See [web](web/) for the online service and local setup.

## License and credit

The original Windows code uses [GPLv3 only](LICENSE). The original site uses [AGPLv3 only](web/LICENSE). Preserve **TaigaRS by a2z453** as specified in [NOTICE](NOTICE) and [web/NOTICE](web/NOTICE). Third-party dependencies and [Lucide icons](assets/lucide/LICENSE) retain their own terms. Hayase and AniList are separate projects.
