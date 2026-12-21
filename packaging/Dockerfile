FROM ubuntu:22.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        build-essential ca-certificates clang curl git pkg-config \
        libfontconfig-dev libfreetype-dev libvulkan-dev libwayland-dev \
        libx11-xcb-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev \
    && rm -rf /var/lib/apt/lists/*
