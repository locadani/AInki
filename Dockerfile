# syntax=docker/dockerfile:1
# A static musl binary on a distroless base, with the built web app next to it.

FROM node:26-alpine AS web
WORKDIR /web
COPY app/package.json app/package-lock.json ./
RUN npm ci
COPY app/ ./
RUN npm run build

FROM rust:1-alpine AS toolchain
RUN apk add --no-cache gcc musl-dev
# cargo-auditable embeds the dependency list in the binary, so Trivy can scan the Rust crates
# inside it. cargo-chef builds the dependencies in a layer of their own.
RUN cargo install cargo-auditable --version 0.7.7 --locked \
    && cargo install cargo-chef --version 0.1.78 --locked
WORKDIR /src

# Only the manifests reach the recipe, so the cook layer stays cached until a dependency changes.
FROM toolchain AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM toolchain AS build
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --release --locked --bin anki --recipe-path recipe.json
COPY . .
RUN cargo auditable build --release --locked --bin anki \
    && cp target/release/anki /anki

FROM gcr.io/distroless/static-debian13:nonroot
COPY --from=build /anki /usr/local/bin/anki
COPY --from=web /web/build /app/build
COPY config/prices.toml /app/config/prices.toml
ENV BIND=0.0.0.0:8080 \
    APP_DIR=/app/build \
    PRICES_FILE=/app/config/prices.toml \
    COOKIE_SECURE=true \
    RUST_LOG=info
EXPOSE 8080
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/anki"]
