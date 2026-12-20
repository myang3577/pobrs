# Update signing key setup

The auto-updater accepts an update only when `latest.json` is signed with this key. The app
contains the public key. The release workflow signs with the private key, stored as the GitHub
secret `UPDATE_SIGNING_KEY`. Your backup (for example in a password manager) is the only other
copy.

This is not Apple or Windows code signing. It is free.

## 1. Install minisign

```sh
brew install minisign
```

Use minisign 2.x (Homebrew installs 2.x; older 0.x builds do not support SLH-DSA keys).

## 2. Generate the key pair in a temporary folder

```sh
cd "$(mktemp -d)"
minisign -G -W -p pobrs-update.pub -s pobrs-update.key
```

This makes two files:

- `pobrs-update.key`: the private key. Keep it secret.
- `pobrs-update.pub`: the public key. It is safe to share and commit.

`-W` stores the private key without a password. Your backup and GitHub secrets already encrypt it,
and the release workflow cannot type a password.

minisign 2 makes an SLH-DSA key pair by default. Pass `-E` to make an Ed25519 key pair instead. The
app accepts both.

## 3. Back up both files

Save both files where you keep secrets, for example as attachments or secure notes in a password
manager. If the private key is lost, installed copies of pobrs can never verify an update again.

## 4. Add the private key as a GitHub secret

1. Copy the whole private key file (both lines) to the clipboard:

   ```sh
   pbcopy < pobrs-update.key
   ```

2. Open the repository's **Settings → Secrets and variables → Actions** page on GitHub.
3. Click **New repository secret**.
4. **Name:** `UPDATE_SIGNING_KEY`. **Secret:** paste the clipboard.
5. Click **Add secret**.

The secrets page now lists `UPDATE_SIGNING_KEY`.

## 5. Record the public key in the app

The public key is safe to commit. Print it and put the key line (the second line) into the
updater's public key constant in `crates/pob-desktop`:

```sh
cat pobrs-update.pub
```

It has two lines: an `untrusted comment:` line and the key line (which starts with `U0` for
minisign 2's default SLH-DSA key, or `RW` for an Ed25519 key made with `-E`).

## 6. Delete the local copies

After the backup in step 3, the secret in step 4, and recording the public key in step 5:

```sh
rm pobrs-update.key pobrs-update.pub
pbcopy < /dev/null
cd ~
```

The `pbcopy` line clears the clipboard, which still holds the private key.

## Recovery

- **Rebuilding the GitHub secret:** take the private key from your backup and repeat step 4.
- **Lost key:** installed copies can no longer verify updates. Make a new pair (steps 2 to 6), ship
  a release with the new public key, and tell users to install that release by hand once.
- **Leaked key:** do the same as for a lost key, and delete the old key from your backup.
