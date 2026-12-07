# Сборка — в образе с тем же Rust, что rust-toolchain.toml; рантайм — distroless/cc той же Debian (glibc совпадает):
# в нём корневые сертификаты (исходящий HTTPS) и база часовых поясов (без неё пояс организации не найдётся).
FROM rust:1.100.0-slim-trixie AS builder
WORKDIR /build
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/target \
    cargo build --release --locked --bin athletica && cp target/release/athletica /athletica

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=builder /athletica /app/athletica
EXPOSE 8080
ENTRYPOINT ["/app/athletica"]
CMD ["serve"]
