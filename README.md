finance tracker written in rust as a side project
will track transactions and holdings
eventually will have a web app to view everything from

## 🐳 Run it with Docker

Save [`compose.yaml`](compose.yaml) in a folder, then run this there:

```sh
docker compose up -d
```

Open http://127.0.0.1:3000. To update, run `docker compose pull` and then `docker compose up -d` again.

> [!WARNING]
> There is no login yet. Anyone who can reach the port can see and change your data, so keep it on `127.0.0.1`.

Your data is in the `dorsal-data` volume. `docker compose down -v` deletes it.

## 🦀🤑 Setup on a new machine 🤑🦀

**Requires:** [Git](https://git-scm.com/), [Rust](https://rustup.rs/) (via rustup) and [Node.js](https://nodejs.org/) 22 or newer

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

# 5. Build the frontend
cd frontend
npm ci
npm run build
cd ..

# 6. Run, then open http://127.0.0.1:3000
cargo run -p dorsal-web
```

> [!IMPORTANT]
> This creates an empty database. To keep existing data, close the app and copy `dorsal.db` (plus any `-wal` and `-shm` files) into the project folder before `sqlx database setup`.

Run all `cargo` and `sqlx` commands from the repo root. `DATABASE_URL` is relative to where you run them.

## 📦 Layout

| Folder | What it is |
| --- | --- |
| `crates/dorsal-core` | Models, queries, migrations, portfolio maths and price providers. No web code. |
| `crates/dorsal-web` | Axum server: the API, and the built frontend. Depends on `dorsal-core`. |
| `frontend` | Svelte and TypeScript web app. Only talks to the server through `/api`. |

`.sqlx/` stays at the repo root and holds the offline query data used by CI.

## 🛠️ Development

To work on the frontend, run the server and Vite side by side. Vite reloads the page as you edit and passes API calls to the server.

```sh
cargo run -p dorsal-web           # terminal 1
cd frontend && npm run dev        # terminal 2, then open http://localhost:5173
```

`npm run check` type-checks it. `npm run build` updates what the server serves.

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