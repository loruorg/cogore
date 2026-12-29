---
title: "How to sync your progress across devices"
metaTitle: "How to sync your Cogore progress across devices"
description: "Sign in to Cogore with an email code or a passkey, keep the stars you earned as a guest, and sync your levels, sandbox boards and keys to every device."
order: 10
published: 2026-10-30
updated: 2026-10-30
related: [export-and-import-boards, play-offline, keyboard-shortcuts]
cta:
  text: "Open Settings and sign in. Your guest progress stays on this device either way."
  label: "Open Settings"
  href: /settings#account
---

As a guest, you keep your stars, passed levels and sandbox boards in one browser on one device. Sign in to sync your progress across devices. You can choose which boards to save to your account.

You need an email address or a device that supports passkeys. Accounts are for people 16 or older. Signing in is free.

## 1. See what this device keeps

Open [Settings](/settings) and find **Data**. When you are signed in, the same part is called **This device**. It says: "Cogore keeps a copy of your progress and boards in this browser, so you can use them offline." It lists what is stored:

| Row | What it holds |
|---|---|
| Level progress | Stars and passed levels |
| Sandbox boards | The boards you build |
| Settings | Theme, motion, and board choices |

## 2. Sign in

Select **Account** in the top bar, or go to the account part of [Settings](/settings#account). It says "Sign in to sync your progress and boards." Select **Sign in**. You have two ways in:

| Method | Steps |
|---|---|
| Email code | Type your **Email** and select **Send code**. Cogore sends a 6-digit code: "We send a 6-digit code. No passwords." Type the code and select **Verify**. |
| Passkey | Select **Use a passkey**. Use a passkey that you saved, or create one on this device for a new account. |

A new account asks one question first: "Cogore accounts are for people 16 or older." Select **I am 16 or older** and **Create account**.

When you create a passkey account, Cogore shows recovery codes: "Each code can be used once. These codes will not be shown again." Select **Save codes** to download them as `cogore-recovery-codes.txt`, keep the file in a safe place, then select **I saved the codes**.

## 3. Keep your guest progress

The first time you sign in on a device, the **Keep your progress** sheet gives you a choice. "Keep saved progress in this account, or keep it on this device only. Your local entries stay either way."

| Choice | Result |
|---|---|
| Keep progress in this account | Your guest passes move to the account. Each kept pass becomes a checked run of the account. |
| Keep this device only | The account starts without this device's passes. They stay on this device. |

Closing the sheet keeps the progress in your account.

## 4. Check that your runs sync

When you pass a level while signed in, the report shows the sync state above its buttons:

| Line | Meaning |
|---|---|
| Progress synced. | The server checked the run and saved it. |
| 1 run waiting to sync. | The run is saved on this device and waits for a connection. |
| Progress saved on this device. | The run is not uploaded yet. |

Select **Sync now** to upload waiting runs at once. Runs that you play offline wait on the device and upload when you connect.

The server runs your board again before it saves a pass. A run that fails the server check does not change your account.

## 5. Sync your sandbox boards

Boards that you built as a guest stay on this device after you sign in. The sign-in sheet says: "Your local boards stay on this device."

To put a board in your account:

1. Open the board in the [sandbox](/sandbox).
2. Select **Board file**.
3. Select **Save to account**.

In [My boards](/boards), the label changes from **On this device** to **Account board**. The sandbox shows the sync state under the board:

- "Connected. Changes sync automatically."
- "Offline. Changes will sync when you connect."

To move a board without an account, use a file: [How to export and import a board file](/guides/export-and-import-boards).

## 6. Sign in on the second device

On the other device, open Cogore and sign in with the same email address or passkey. Your stars and passed levels come from the account. Account boards show in **My boards**.

If you changed keyboard keys in **Settings** > **Keyboard**, they follow you too: "Your keys are saved on this device and in your account." [How to build a board with the keyboard](/guides/keyboard-shortcuts) lists the keys.

## 7. Keep the account safe

In **Settings** > **Sign-in and security** you can:

- Select **Add passkey** to sign in without an email code.
- Select **Add authenticator** to add a second step to email sign-in.
- Check **Sessions** and select **Sign out everywhere** if you lost a device.

"If you lose all second factors and recovery codes, account recovery requires an email code and a 72-hour wait." Start it at [Recover account](/recover).

## Troubleshooting

| Message | Cause and fix |
|---|---|
| Wait 30s to request another code. | You asked for a code a moment ago. Wait, then select **Resend code**. |
| The security check is unavailable. Reload to try again. | The bot check did not load. Reload the page. |
| Sign-in could not open. Check your connection, then reload. | Sign-in needs a connection. Connect and reload. |
| 1 run waiting to sync. (it stays) | Select **Sync now**. If it stays, check the connection. |
| A board is missing on the second device | It is a device board. Open it on the first device and select **Save to account**. |

To delete your account and data, use **Delete account** under **Privacy** in Settings. Deletion runs 7 days after you ask. The [privacy policy](/privacy) explains what is kept and for how long.
