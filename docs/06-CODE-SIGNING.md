---
title: Windows Code Signing & SmartScreen Remediation Guide
type: workflow
summary: SignPath OSS、Azure Artifact Signing 与 PFX 签名及 CI 配置
code_paths:
  - scripts/sign-windows.ps1
  - .github/workflows/build.yml
  - .github/workflows/publish-release.yml
  - src-tauri/app.manifest
tags: [signing, ci, release, smartscreen]
status: active
updated: 2027-01-02
---

> 关联：[[00_INDEX]] | [[00-ROADMAP]]

# Windows Code Signing & SmartScreen Remediation Guide

When distributing `twinkle-rs.exe` and `Twinkle RS_*_x64-setup.exe` publicly, Windows shows **"Open File - Security Warning (Unknown Publisher)"** or **Microsoft Defender SmartScreen** until binaries are Authenticode-signed with a publicly trusted CA certificate and build reputation.

This repository is pre-configured with:
- Clean MIT `LICENSE` and `README.md#code-signing-policy`
- Explicit `asInvoker` Windows 10/11 manifest (`src-tauri/app.manifest`) & PE VersionInfo metadata (`src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`)
- Per-user NSIS installer (`installMode: "currentUser"`, no UAC elevation prompt)
- Multi-provider signing script (`scripts/sign-windows.ps1`) including the Tauri v2 NSIS `*.tmp` uninstaller signing workaround
- Automatic CI signing in `.github/workflows/build.yml` + release publishing in `.github/workflows/publish-release.yml`

---

## Option 1 (Recommended for Open Source): SignPath Foundation (Free)

SignPath Foundation issues free HSM-backed code signing certificates to qualifying open-source GitHub repositories built exclusively on GitHub-hosted runners.

### 1. Prerequisites already done in this repo
- Public repository under MIT `LICENSE`
- `## Code signing policy` section on `README.md` with attribution, roles, and privacy policy
- Automated GitHub-hosted CI build (`windows-2022`) producing `twinkle-rs-windows-x64`

### 2. One-time manual steps (repository owner)
1. Enable **2FA** on your GitHub account.
2. Publish at least one public GitHub Release (so SignPath reviewers can inspect the released software).
3. Apply at https://signpath.org/apply (or https://signpath.io/solutions/open-source-community) referencing `https://github.com/xiaohe2486-design/twinkle-rs-neon`.
4. After approval, configure SignPath:
   - Link **GitHub.com** as Trusted Build System and install the **SignPath GitHub App** on this repository.
   - Create a **Project** (`twinkle-rs`), **Signing Policy** (`release-signing`), and **Artifact Configuration** (`zip-with-exes` matching `*.exe`).
   - Add a CI user and generate `SIGNPATH_API_TOKEN`.
5. In GitHub **Settings → Secrets and variables → Actions**:
   - **Secret**: `SIGNPATH_API_TOKEN`
   - **Variables**:
     - `SIGNPATH_ENABLED` = `true`
     - `SIGNPATH_ORGANIZATION_ID` = `<your SignPath org GUID>`
     - `SIGNPATH_PROJECT_SLUG` = `twinkle-rs` (optional override)
     - `SIGNPATH_SIGNING_POLICY_SLUG` = `release-signing` (optional override)
     - `SIGNPATH_ARTIFACT_CONFIG_SLUG` = `zip-with-exes` (optional override)

### 3. Signing a release
Push a `v*` tag (e.g. `git tag v0.2.0 && git push origin v0.2.0`) or manually dispatch `build.yml` with `sign_with_signpath = true`. Approve the signing request in the SignPath dashboard; once signed, `twinkle-rs-windows-x64-signed` is uploaded and automatically preferred by `publish-release.yml`.

---

## Option 2: Azure Artifact Signing (Fastest Commercial Path, ~$9.99/mo)

1. Create an **Azure Artifact Signing** account, complete identity verification, and create a Certificate Profile.
2. Create an Entra ID App Registration with `Artifact Signing Certificate Profile Signer` role.
3. Add GitHub Actions **Secrets**:
   - `AZURE_SIGNING_ENDPOINT` (e.g. `https://wus2.codesigning.azure.net`)
   - `AZURE_SIGNING_ACCOUNT`
   - `AZURE_SIGNING_PROFILE`
   - `AZURE_CLIENT_ID`
   - `AZURE_CLIENT_SECRET`
   - `AZURE_TENANT_ID`
4. `.github/workflows/build.yml` automatically detects these secrets, installs `artifact-signing-cli`, and signs `twinkle-rs.exe`, the NSIS uninstaller, the NSIS setup `.exe`, and `probe.exe`.

---

## Option 3: OV/EV PFX Certificate (`signtool.exe`)

If you hold a `.pfx` code signing certificate:
1. Base64-encode the `.pfx` file:
   ```powershell
   [Convert]::ToBase64String([IO.File]::ReadAllBytes("cert.pfx")) | Set-Clipboard
   ```
2. Add GitHub Actions **Secrets**:
   - `WINDOWS_CERTIFICATE` (base64 `.pfx`)
   - `WINDOWS_CERTIFICATE_PASSWORD`
3. Optional **Variable**:
   - `WINDOWS_TIMESTAMP_URL` (defaults to `http://timestamp.digicert.com`)

---

## Post-Signing: Accelerating SmartScreen Reputation

> Note: Since 2024, Microsoft treats newly issued OV and EV certificates equally for SmartScreen reputation (no instant bypass).

1. **Always sign every release with the exact same certificate** so reputation carries across versions.
2. **Submit each signed release** to Microsoft Security Intelligence for false-positive / reputation review:
   https://www.microsoft.com/en-us/wdsi/filesubmission (choose *Software developer*).
3. Note for users with **Windows 11 Smart App Control** enabled: only properly signed binaries with valid CA trust chains can run without disabling Smart App Control.
