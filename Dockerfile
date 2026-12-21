FROM rust:bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY web web
RUN cargo build --release --locked && strip target/release/replyforge

FROM debian:bookworm-slim
RUN mkdir /data && chown 10001:10001 /data
COPY --from=build /app/target/release/replyforge /usr/local/bin/replyforge
ENV DATABASE_PATH=/data/replyforge.sqlite BIND=0.0.0.0:8000
USER 10001:10001
VOLUME ["/data"]
EXPOSE 8000
ENTRYPOINT ["replyforge"]
