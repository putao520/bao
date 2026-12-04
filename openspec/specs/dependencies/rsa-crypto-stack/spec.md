# dependencies/rsa-crypto-stack Specification

## Purpose

Governs how Bao's RSA-using faces (DBSC proof signing in servo net, WebCrypto RSA in servo script) pin and consume the `rsa` crate, preventing fresh-resolution breakage and keeping the dependency on the stable final line.

## Requirements

### Requirement: No loose pre-release requirements
A dependency on a pre-release crate line SHALL use an exact pin (`=X.Y.Z-rc.N`), never a `>=` or caret-style requirement that can silently select a different (final) release with a changed API.

#### Scenario: Loose req rejected
- **WHEN** any manifest in the rsa-consuming faces declares `rsa = ">=…-rc.N"` or another range reaching `0.10.0`
- **THEN** that declaration is a defect and must be replaced by an exact pin or a final-compatible requirement

### Requirement: rc-to-final migration
The in-tree `rsa` consumers SHALL migrate from the `0.10.0-rc.19` API to the `0.10.0` final API (renamed key types and the `pkcs1v15` feature gate), so the exact rc pin can be removed.

#### Scenario: Code builds against final
- **WHEN** the DBSC key module and the WebCrypto RSA implementation are compiled against `rsa 0.10.0` final
- **THEN** both compile green on the farm gate and their signing/verification behavior is preserved

#### Scenario: Pin admits only the final line
- **WHEN** the migration lands
- **THEN** the dependency requirement admits `0.10.0` (and later patch releases of that line) and excludes future incompatible minor lines per semver

### Requirement: Republish closure after migration
The crates containing the migrated rsa consumers SHALL be republished after the migration and verified on the registry.

#### Scenario: Registry verification
- **WHEN** `bao-servo-net` and `bao-servo-script` are republished with the migrated code
- **THEN** each upload is curl-verified to the new version and isolated package verification passes against the final rsa line
