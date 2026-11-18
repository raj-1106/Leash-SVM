# Release Process: Leash for Solana

The order matters. On NEAR, a history rewrite after tagging broke the hash match and forced a rebuild and redeploy. Follow these steps in this order, and do not rewrite history after step 2.

## Steps

1. **Freeze.** All tests in TEST_PLAN.md pass on `main`. Commit.
2. **Tag.** `git tag vX.Y.Z` on that commit. Push the tag.
3. **Build twice.** Reproducible build from the tag in the pinned image, in two clean clones:
   ```
   solana-verify build --library-name leash
   ```
   Both clones must produce the same program hash. Record it.
4. **Deploy.** Deploy exactly those bytes to devnet.
5. **Check on-chain.** `solana-verify get-program-hash <PROGRAM_ID> --url devnet` equals the build hash.
6. **Publish.** Commit `release.json` with the tag, commit, image digest, program ID, hash and deploy transaction. Push.
7. **Verify.** `git diff vX.Y.Z HEAD -- programs/ Cargo.toml Cargo.lock rust-toolchain.toml` is empty. `leash verify` on a fresh vault returns the expected verdict.
8. **Accept.** Run the devnet acceptance steps in TEST_PLAN.md section 5.

## release.json (shape)

```json
{
  "release_tag": "v0.1.0",
  "commit": "<sha>",
  "build_image": "<image>@sha256:<digest>",
  "network": "devnet",
  "program_id": "<pubkey>",
  "program_hash": "<sha256>",
  "upgrade_authority": "<pubkey or null if burned>",
  "deploy_tx": "<signature>"
}
```

## Upgrade authority

| Stage | Authority |
|---|---|
| Devnet, before audit | Developer key. Verifier reports `UPGRADEABLE`; release notes say so. |
| Mainnet | Burned, or a published multisig (for example Squads). Verifier checks it against `release.json`. |

## Secrets

- Deploy keys and agent keys live outside the repository, in gitignored files or environment variables.
- Before every release: search the tree and the full history for keys and personal strings.
