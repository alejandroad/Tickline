#!/bin/sh
# Redraws the README's images from the gallery: each chart as Tickline writes
# it, on a card of its theme's surface colour, so it reads on any page.
#
#   assets/update.sh
set -eu
cd "$(dirname "$0")/.."

charts="grouped-bars area lines stacked-bars horizontal-bars"
gallery=$(mktemp -d)
trap 'rm -rf "$gallery"' EXIT
cargo run --quiet --example gallery -- "$gallery"

for theme in light dark; do
  for chart in $charts; do
    svg="$gallery/$chart-$theme.svg"
    json="$gallery/$chart-$theme.json"
    surface=$(sed -E 's/.*"surface":"([^"]*)".*/\1/' "$json")
    border=$(sed -E 's/.*"grid":"([^"]*)".*/\1/' "$json")
    size=$(sed -E 's/^<svg [^>]* width="([0-9]+)" height="([0-9]+)".*/\1 \2/' "$svg")
    width=$((${size% *} + 48)) height=$((${size#* } + 44))
    {
      printf '<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s" viewBox="0 0 %s %s">' \
        "$width" "$height" "$width" "$height"
      printf '<rect x="0.5" y="0.5" width="%s" height="%s" rx="16" fill="%s" stroke="%s"/>' \
        "$((width - 1))" "$((height - 1))" "$surface" "$border"
      sed 's/^<svg /<svg x="24" y="22" /' "$svg"
      printf '</svg>\n'
    } > "assets/$chart-$theme.svg"
  done
done
