finance tracker written in rust as a side project
will track transactions and holdings
eventually will have a web app to view everything from

## 🦀🤑 Setup on a new machine 🤑🦀

**Requires:** [Git](https://git-scm.com/) and [Rust](https://rustup.rs/) (via rustup)

```sh
# 1. Get the code
git clone https://github.com/andrewSmellz/dorsal-finance
cd dorsal-finance

# 2. Install tooling
rustup update stable
cargo install sqlx-cli --version "^0.9" --no-default-features --features sqlite

# 3. Configure and create the database
cp .env.example .env
sqlx database setup --source crates/dorsal-core/migrations

# 4. Check everything works
cargo test --workspace

# 5. Run
cargo run -p dorsal-core
```

> [!IMPORTANT]
> This creates an empty database. To keep existing data, close the app and copy `dorsal.db` (plus any `-wal` and `-shm` files) into the project folder before `sqlx database setup`.

Run all `cargo` and `sqlx` commands from the repo root. `DATABASE_URL` is relative to where you run them.

## 📦 Layout

| Crate | What it is |
| --- | --- |
| `crates/dorsal-core` | Models, queries, migrations, portfolio maths and price providers. No web code. |
| `crates/dorsal-web` | Axum server, depends on `dorsal-core` (work in progress). |

`.sqlx/` stays at the repo root and holds the offline query data used by CI.

## 🛠️ Development

```sh
# wipe and rebuild the dev database after editing the init migration
sqlx database reset -y --source crates/dorsal-core/migrations

# regenerate offline query data after changing any query! macro or migration
cargo sqlx prepare --workspace

# same checks as CI
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo sqlx prepare --workspace --check
```

Commit `.sqlx/` and `Cargo.lock` with any change that touches them.