<div align="center">

<img src="docs/pictures/logo.svg" width="96" alt="Cairrin's logo">

# Cairrin

**A calm, smooth file explorer for Windows 11.**

[![Latest release](https://img.shields.io/github/v/release/mdrumanbadsha35-a11y/Cairrin)](https://github.com/mdrumanbadsha35-a11y/Cairrin/releases/latest)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
![Written in Rust](https://img.shields.io/badge/written_in-Rust-B7410E)

### [⬇ Download Cairrin.zip](https://github.com/mdrumanbadsha35-a11y/Cairrin/releases/latest/download/Cairrin.zip)

About 33 MB, free and open source, no account

</div>

Cairrin opens your folders in place of File Explorer, or beside it. It shows little until you
need it, and everything in it moves the way things do in the real world.

## What makes it special

### Everything glides

- One soft light follows your pointer, from row to row and from button to button.
- Open a folder and it slides in from the right, with its path and the tab's name. Go back and it
  comes from the left.
- Lists scroll smoothly, and give a little at the end instead of stopping dead.

### Photos are there before you are

In a folder full of photos or videos, the pictures are made ready ahead of your scrolling. Nikon raw
photos show the camera's own preview.

### A black that means it

The Black (OLED) theme is truly black, without lines or grey boxes. Only what matters is lit: the
light under your pointer and what you selected glow in your Windows accent colour.

### It stays out of the way

- **A quiet window.** Short right-click menus, few buttons. The rest is one click further.
- **A sidebar that folds** to a narrow strip of icons. Point at one and it says its name.
- **Win+E brings you back** to the tab you were on.
- **Private.** No account and no tracking. See [what goes online](#what-goes-online).

It also has tabs, two folders side by side, tags, archives that open like folders, a preview when you
press Space, and close to 2,000 colour themes.

## Install

You need 64-bit Windows 11.

1. Download [Cairrin.zip](https://github.com/mdrumanbadsha35-a11y/Cairrin/releases/latest/download/Cairrin.zip).
2. Right-click it and choose **Extract All**.
3. In the folder that opens, double-click **Install Cairrin**.
4. Windows may say "Windows protected your PC", because Cairrin isn't signed with a paid
   certificate. Click **More info**, then **Run anyway**.

No administrator rights are needed. Cairrin is then in the Start menu.

**To open every folder with it,** go to **Settings, General** and choose to use Cairrin instead of
Explorer. Win+E, This PC and the Recycle Bin come along. The same place switches it back. Windows'
own Explorer stays installed: it also draws the taskbar and the desktop.

**To update,** download the new zip and install it the same way. Your settings stay.

**To remove it,** switch back to Explorer in **Settings, General** first, then double-click
**Uninstall Cairrin** in the extracted folder.

## Keys

| Key | What it does |
|---|---|
| Win+E | Back to Cairrin, on the tab you were on |
| Ctrl+T | A new tab |
| Space | Preview the selected file |

All the others are in **Settings, Shortcuts**, where you can change them too.

## What goes online

Nothing about you or your files is sent anywhere. Cairrin asks GitHub for the list of themes when you
open **Settings, Themes**, and for a theme when you install it. The [privacy page](PRIVACY.md) has
the whole list.

## Questions

**Why does it use some memory after I close the window?** It waits in the background, so that the next
folder opens at once and Win+E works. **Settings, General** has a switch.

**Something went wrong.** Please [open an issue](https://github.com/mdrumanbadsha35-a11y/Cairrin/issues/new/choose)
and say what you did and what happened. A screenshot helps.

## Build it yourself

You need [Rust](https://rustup.rs) and the Visual Studio Build Tools with "Desktop development with C++".

```
cargo run --release -p rf-app --bin cairrin
```

[CONTRIBUTING.md](CONTRIBUTING.md) has the rest.

## Where it comes from

Cairrin is made from [rustyfiles](https://github.com/gelenmedya/rustyfiles) by Özer Güzel and its
contributors, a much larger program with a dock, a desktop and add-ons. Cairrin keeps the file
explorer and goes its own way from there. It is not connected to rustyfiles, so please report
Cairrin's problems here. If you like what is underneath, have a look at the original too.

## Licence

[MIT](LICENSE). The parts others made are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
