<p align="center">
  <img src=".github/readme/hero.png" width="100%" alt="Token Tracker. Your AI usage, limits and cost, day by day. A desktop app for Windows, macOS and Linux that reads Claude Code's logs on your own computer.">
</p>

# Token Tracker

A small desktop app that shows how much AI you've used: how close you are to each usage limit, how many tokens you've spent, and what those tokens would have cost at API prices. Look at it by day, week or month, or pick your own dates.

It works with Claude today. Each AI service is a separate plug-in inside the app, so others can be added later.

<p align="center">
  <a href="https://github.com/shayden649/token-tracker/releases/latest/download/TokenTracker-Windows-setup.exe"><img src="https://img.shields.io/badge/Download-Windows-5E3FBF?style=for-the-badge" alt="Download for Windows" height="40"></a>&nbsp;
  <a href="https://github.com/shayden649/token-tracker/releases/latest/download/TokenTracker-Mac.dmg"><img src="https://img.shields.io/badge/Download-Mac-2A1A47?style=for-the-badge" alt="Download for Mac" height="40"></a>&nbsp;
  <a href="https://github.com/shayden649/token-tracker/releases/latest/download/TokenTracker-Linux.AppImage"><img src="https://img.shields.io/badge/Download-Linux-5B4A7A?style=for-the-badge" alt="Download for Linux" height="40"></a>
</p>

<p align="center"><sub>Free and open source. Every version is on the <a href="https://github.com/shayden649/token-tracker/releases">releases page</a>.</sub></p>

<p align="center">
  <img src=".github/readme/screen-home.png" width="100%" alt="The Home screen: a five-week calendar with one bar for each day, this week's tokens and cost, and today's Claude limits.">
</p>

## What it shows

<table>
  <tr>
    <td width="50%" valign="top">
      <img src=".github/readme/screen-limits.png" alt="The Limits screen, with a meter for the current session and each weekly limit.">
      <p><b>Limits.</b> How much of the current session and each weekly limit is left, when each one is back to full, and whether you're on pace to run out early.</p>
    </td>
    <td width="50%" valign="top">
      <img src=".github/readme/screen-usage.png" alt="The Usage screen, with one bar for each day of the week.">
      <p><b>Usage.</b> Tokens for a day, a week or a month, split by model, by computer or by tool, and by kind of token.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src=".github/readme/screen-cost.png" alt="The Cost screen, with a table of cost for each model and a price table.">
      <p><b>Cost.</b> What the same tokens would cost if you paid for each one, next to what your plan costs. You can edit the price table.</p>
    </td>
    <td width="50%" valign="top">
      <img src=".github/readme/screen-providers.png" alt="The Providers screen, showing Claude and where each of its numbers comes from.">
      <p><b>Providers.</b> Where each number comes from and whether that source is working.</p>
    </td>
  </tr>
</table>

The screenshots use sample numbers.

## Install

Pick your system. The installers aren't signed with a paid certificate, so each system asks you to confirm the first time.

| System | Download | How to install |
| --- | --- | --- |
| **Windows 10 or 11** | [TokenTracker-Windows-setup.exe](https://github.com/shayden649/token-tracker/releases/latest/download/TokenTracker-Windows-setup.exe) | Run it. If Windows says it protected your PC, choose **More info**, then **Run anyway**. It installs for your user only, so it doesn't ask for an administrator. |
| **Mac** (Apple Silicon or Intel, macOS 11 or later) | [TokenTracker-Mac.dmg](https://github.com/shayden649/token-tracker/releases/latest/download/TokenTracker-Mac.dmg) | Open it and drag Token Tracker to Applications. The first time you open the app, macOS blocks it: go to **System Settings > Privacy & Security** and choose **Open Anyway**. |
| **Linux** (64-bit) | [TokenTracker-Linux.AppImage](https://github.com/shayden649/token-tracker/releases/latest/download/TokenTracker-Linux.AppImage) or [TokenTracker-Linux.deb](https://github.com/shayden649/token-tracker/releases/latest/download/TokenTracker-Linux.deb) | AppImage: make it executable (`chmod +x TokenTracker-Linux.AppImage`) and run it. Debian or Ubuntu: `sudo apt install ./TokenTracker-Linux.deb`. |

Token Tracker starts when you sign in and stays in the tray or menu bar. You can turn that off in Settings. It needs Claude Code on the same computer, since that's where the numbers come from.

To update, install the newer version over the old one. Your settings and history are kept.

## Where the numbers come from

- **Usage** comes from the session logs Claude Code already keeps on your computer. Token Tracker only reads them.
- **Limits** come from your Claude account's usage page, read with the sign-in Claude Code already has. Claude has no official feed for limits, so this part is unofficial and could stop working if Claude changes it.
- **API usage** is optional. Add a Claude Console admin key in Settings to include it.
- **Cost** is tokens multiplied by the price for each model, from a price table you can edit.

Everything stays on your computer unless you turn on sync.

## Sync between computers (optional)

If you use Claude on two computers, each one can show the combined history. Sync goes through a Cloudflare Worker that you run in your own Cloudflare account, on the free plan. Nobody else's server is involved. The Worker is in `build/sync-worker`.

1. In your Cloudflare account, create a D1 database called `token-tracker-sync` and put its ID in `build/sync-worker/wrangler.jsonc`.
2. In `build/sync-worker`, run `npm install`, then `npm run migrate`.
3. Make up a private key of at least 24 letters and numbers. Save its SHA-256 as the Worker's secret with `npx wrangler secret put SYNC_KEY_SHA256`. The Worker never stores the key itself.
4. Run `npm run deploy`.
5. On each computer, go to **Settings > Sync** and enter the address: your Worker's address, a slash, then your key.

## Build it yourself

You need [Node.js](https://nodejs.org) and [Rust](https://rustup.rs), plus the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system.

```sh
cd build
npm install
npm run tauri dev
```

To make an installer, run `npm run tauri build -- --bundles nsis` on Windows, `npm run tauri build -- --bundles app,dmg` on a Mac, or `npm run tauri build -- --bundles appimage,deb` on Linux.

`npm run dev` on its own opens the screens in a browser with sample data, which is handy for working on the design.

The app is built with Tauri 2 (Rust), Svelte 5 and Tailwind 4.

## License

[MIT](LICENSE).

## About

I built Token Tracker for my own two computers and I'm sharing it as it is. It isn't made by or connected to Anthropic.
