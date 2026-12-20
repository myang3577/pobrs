# Update signing key setup

The auto-updater accepts an update only when `latest.json` is signed with this key. The app
contains the public key. The release workflow signs with the private key, stored as the GitHub
secret `UPDATE_SIGNING_KEY`. Store the only other copy in a password manager (for example,
1Password).

This is not Apple or Windows code signing. It is free.

## 1. Install the tools

```sh
brew install minisign 1password-cli
```

In the 1Password app, open Settings → Developer and turn on **Integrate with 1Password CLI**. Then
check that the CLI can read your vaults:

```sh
op vault list
```

## 2. Generate the key pair in a temporary folder

```sh
cd "$(mktemp -d)"
minisign -G -W -p pobrs-update.pub -s pobrs-update.key
```

`-W` stores the private key without a password. 1Password and GitHub secrets already encrypt it,
and CI cannot type a password.

## 3. Save both files in 1Password

```sh
op document create pobrs-update.key --title "pobrs update signing key" --vault Private
op document create pobrs-update.pub --title "pobrs update signing public key" --vault Private
```

Use another vault name if `Private` is not yours (`op vault list`).

## 4. Store the private key as the GitHub secret

The key goes from 1Password straight to GitHub and does not show on screen:

```sh
op document get "pobrs update signing key" --vault Private \
  | gh secret set UPDATE_SIGNING_KEY --repo myang3577/pobrs
```

Check it:

```sh
gh secret list --repo myang3577/pobrs
```

The list shows `UPDATE_SIGNING_KEY`.

## 5. Delete the local copies

```sh
rm pobrs-update.key pobrs-update.pub
cd ~
```

## 6. Record the public key in the app

The public key is safe to commit. Print it and put the key line into the updater's public key
constant in `crates/pob-desktop`:

```sh
op document get "pobrs update signing public key" --vault Private
```

It has two lines: an `untrusted comment:` line and the key, which starts with `RW`.

## Recovery

- **Rebuilding the GitHub secret:** run step 4 again. 1Password has the key.
- **Lost key:** installed copies can no longer verify updates. Make a new pair (steps 2 to 6),
  ship a release with the new public key, and tell users to install that release by hand once.
- **Leaked key:** do the same as for a lost key, and delete the old key from 1Password.
