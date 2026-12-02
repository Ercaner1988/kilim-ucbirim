#!/usr/bin/env bash
set -eu
cd -- "$(dirname -- "$0")"

printf '%s\n' 'DOING — Varsayılan kısayollar, etkin etiketler ve arayüz sınamaları'
cargo test --workspace
printf '%s\n' 'DONE — Otomatik çalışma alanı sınamaları' \
  'TODO — Fare eylemlerinin ve modal işlemlerin tam kısayol kapsamı' \
  'WAITING — Windows/Türkçe klavyede tuş teslimi, fare ipuçları ve kayıt düğmesi görsel kontrolü'
