---
title: "Keyring on Linux"
description: "What a keyring is, how to install or unlock GNOME Keyring or KWallet, and how Paper Writer remembers your sign-in."
readingTime: 3
---

# Keyring on Linux

Paper Writer on Linux keeps your GitHub and Overleaf sign-ins in the system keyring. This page
explains what that is, how to install one, and what to do when the app says it cannot remember your
sign-in.

## What is a keyring?

A keyring is the password safe that comes with your desktop. GNOME calls it **GNOME Keyring**; KDE
calls it **KWallet**. It stores small secrets, such as your GitHub token, encrypted on this computer.
You unlock it with your login password. Other apps cannot read the secrets while it is locked.

Paper Writer never writes a token to a plain file. If this computer has no keyring, sign-in still
works for the current session, but it is not remembered after you quit.

## Install GNOME Keyring

On Ubuntu, Debian and Fedora it is usually already installed. If it is missing, open a terminal and
run the command for your system:

- **Ubuntu or Debian:** `sudo apt install gnome-keyring`
- **Fedora:** `sudo dnf install gnome-keyring`

Then log out and log in again, so the keyring starts with your desktop.

## Or use KWallet

On KDE Plasma, **KWallet** takes the place of GNOME Keyring and usually starts with the desktop. If
it is not there, install **KWalletManager** from your software centre and make sure KWallet is
enabled. Paper Writer uses KWallet's Secret Service, so no extra setting is needed inside the app.

## Unlock it

The keyring normally unlocks when you log in. If you changed your password or use automatic login,
it can stay locked:

- **GNOME:** open **Passwords and Keys** from your apps and unlock the **Login** keyring.
- **KDE:** open **KWalletManager** and unlock your wallet.

You can also log out and log in again. The keyring is ready when its window shows it unlocked.

If you sign out in Paper Writer while the keyring is locked, the old entry can stay in it. The app no
longer uses it; to delete it, open the keyring as above and remove the entry whose name contains "Paper Writer".

## Create the first keyring

A small desktop without a login keyring has none yet. Click **Try again** in **Settings › All projects › Account**:
your system asks for a new keyring password, and the app saves the sign-in.

## Save the sign-in you already have

You do not need to sign in again or go back to GitHub. Open **Settings › All projects › Account** in Paper Writer
and click **Try again** in the notice. The app saves the sign-in it already has into the keyring.

If you quit the app before installing a keyring, sign in once more after the keyring is ready. Later
sign-ins are remembered.
