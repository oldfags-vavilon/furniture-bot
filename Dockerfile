FROM rust:1-slim-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY data ./data
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /data furniture
COPY --from=build /app/target/release/furniture-bot /usr/local/bin/furniture-bot
USER furniture
WORKDIR /data
ENV DATABASE_PATH=/data/furniture.db
VOLUME /data
CMD ["furniture-bot"]
