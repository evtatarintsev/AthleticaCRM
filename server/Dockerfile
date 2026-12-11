# Сборка — в образе с тем же Rust, что rust-toolchain.toml; рантайм — distroless/cc той же Debian (glibc совпадает):
# в нём корневые сертификаты (исходящий HTTPS) и база часовых поясов (без неё пояс организации не найдётся).
FROM rust:1.100.0-slim-trixie AS builder
WORKDIR /build
COPY . .
ARG CARGO_PROFILE=release
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/target \
    cargo install --path crates/server --locked --bin athletica --profile "$CARGO_PROFILE" --target-dir /build/target --root /output

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=builder /output/bin/athletica /app/athletica
EXPOSE 8080
ENTRYPOINT ["/app/athletica"]
CMD ["serve"]
