# ---- frontend ----
FROM node:22-slim AS frontend
WORKDIR /src
# dependencies first, so editing the code doesn't reinstall them
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# ---- server ----
FROM rust:1-trixie AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY .sqlx .sqlx
COPY crates crates
# check queries against .sqlx, since there's no database here
ENV SQLX_OFFLINE=true
# the cache mounts keep dependencies between builds; they aren't part of the image,
# so the finished binary has to be copied out
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p dorsal-web \
    && cp target/release/dorsal-web /dorsal-web

# ---- what actually runs ----
FROM debian:trixie-slim
# needed to make HTTPS requests to Yahoo
COPY --from=server /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=server /dorsal-web /usr/local/bin/dorsal-web
COPY --from=frontend /src/dist /app/frontend

# runs as a normal user that can only write to /data
RUN install -d -o 1000 -g 1000 /data
USER 1000:1000
VOLUME /data

ENV DATABASE_URL=sqlite:///data/dorsal.db \
    FRONTEND_DIR=/app/frontend \
    BIND_ADDR=0.0.0.0:3000
EXPOSE 3000
CMD ["dorsal-web"]