# Entorno para compilar libmpv.so.2 (ver LEEME.md). La base es la mínima que admite Mado en Linux.
# libvulkan-dev son solo cabeceras: libplacebo las incluye aunque Vulkan esté desactivado.
FROM ubuntu:24.04@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      build-essential ca-certificates curl hwdata meson nasm ninja-build pkg-config python3-jinja2 xz-utils \
      libasound2-dev libdrm-dev libegl-dev libfontconfig-dev libfreetype-dev libfribidi-dev libharfbuzz-dev \
      libpulse-dev libva-dev libvulkan-dev libwayland-dev libxkbcommon-dev wayland-protocols zlib1g-dev \
    && rm -rf /var/lib/apt/lists/* && install -d -m 1777 /opt/libmpv
