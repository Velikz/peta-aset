#!/bin/sh
# Cadangan harian Peta Aset: salinan database yang aman saat server jalan,
# ditambah foto. Simpan 14 cadangan terakhir. Contoh cron (jam 2 pagi):
#   0 2 * * * /usr/local/bin/cadangkan.sh >> /var/log/peta-aset-cadangan.log 2>&1
# Opsional: salin ke Google Drive dengan rclone (atur dulu: rclone config),
#   lalu isi RCLONE_TUJUAN, misal "gdrive:peta-aset".
set -eu

DATA="${PETA_DATA:-/var/lib/peta-aset}"
TUJUAN="${CADANGAN_DIR:-/var/backups/peta-aset}"
SIMPAN="${CADANGAN_SIMPAN:-14}"
RCLONE_TUJUAN="${RCLONE_TUJUAN:-}"
WAKTU="$(date +%Y%m%d-%H%M)"

mkdir -p "$TUJUAN"
KERJA="$(mktemp -d)"
trap 'rm -rf "$KERJA"' EXIT

PETA_DATA="$DATA" "${PETA_BIN:-/usr/local/bin/peta-aset-server}" cadangkan "$KERJA/peta-aset.db"
tar -C "$KERJA" -cf "$TUJUAN/peta-aset-$WAKTU.tar" peta-aset.db
tar -C "$DATA" --exclude=foto/sementara -rf "$TUJUAN/peta-aset-$WAKTU.tar" foto
gzip -f "$TUJUAN/peta-aset-$WAKTU.tar"
echo "$(date) cadangan dibuat: $TUJUAN/peta-aset-$WAKTU.tar.gz"

# Hapus cadangan lama.
ls -1t "$TUJUAN"/peta-aset-*.tar.gz | tail -n +"$((SIMPAN + 1))" | while read -r lama; do rm -f "$lama"; done

if [ -n "$RCLONE_TUJUAN" ]; then
  rclone copy "$TUJUAN/peta-aset-$WAKTU.tar.gz" "$RCLONE_TUJUAN"
  echo "$(date) disalin ke $RCLONE_TUJUAN"
fi
