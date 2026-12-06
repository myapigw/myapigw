# MyAPIGW 控制面 —— 企业自托管用的镜像。
#
# **三段**：前端产物 → 单二进制 → 运行时。
# 前端产物要**在编译 Rust 之前**做好 —— `rust-embed` 是编译期就把 webapp/dist
# 塞进二进制的，顺序反了二进制里就是空的。
#
# 构建：
#   docker build -f deploy/Dockerfile -t myapigw:0.0.1 .
# 跑：
#   docker run -p 8420:8420 -v myapigw-data:/var/lib/myapigw myapigw:0.0.1

# ---- 1. 前端 ----
FROM node:24-alpine AS web
WORKDIR /src
COPY webapp/package.json webapp/package-lock.json ./webapp/
RUN cd webapp && npm ci
COPY webapp ./webapp
RUN cd webapp && npm run build

# ---- 2. 单二进制 ----
FROM rust:1-bookworm AS build
WORKDIR /src

# 先把依赖编一遍 —— 改代码时这一层是缓存着的。
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN mkdir -p crates/core/src crates/myapigw/src \
    && echo "" > crates/core/src/lib.rs \
    && echo "" > crates/myapigw/src/lib.rs \
    && cargo build --release -p myapigw || true

# 真的编一次。前端的产物得先在。
COPY webapp ./webapp
COPY --from=web /src/webapp/dist ./webapp/dist
RUN touch crates/core/src/lib.rs crates/myapigw/src/lib.rs \
    && cargo build --release -p myapigw \
    && strip target/release/myapigw

# ---- 3. 运行时 ----
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=build /src/target/release/myapigw /usr/local/bin/myapigw

# 策略、配额、审计归档都在这儿。
ENV MYAPIGW_DATA_DIR=/var/lib/myapigw
VOLUME ["/var/lib/myapigw"]

# 只听本机 —— 前面该有反向代理，证书和认证不是这个容器的事。
EXPOSE 8420
ENTRYPOINT ["/usr/local/bin/myapigw"]
CMD ["serve", "--host", "0.0.0.0", "--port", "8420"]
