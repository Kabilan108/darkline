# shellcheck shell=sh
# Sourced after brand.sh by both the Linux packages and the release tarball.
# word KEY LOCALE: a message of crates/i18n/locales/LOCALE.ftl (a one-line one).
word() {
  sed -n "s/^$1 = //p" "$ROOT/crates/i18n/locales/$2.ftl"
}

desktop_entry() { # Exec command
  sed -e "s|@NAME@|$NAME|g" -e "s|@ID@|$ID|g" -e "s|@EXEC@|$1|g" \
    -e "s|@GENERIC@|$(word desktop-generic-name en)|" -e "s|@COMMENT@|$(word setup-tagline en)|" "$ROOT/packaging/linux/app.desktop"
  # What kind of app it is and its line, in every language the app speaks (launchers pick the
  # desktop's): the locale's tag as freedesktop writes it.
  for f in "$ROOT"/crates/i18n/locales/*.ftl; do
    tag=$(basename "$f" .ftl)
    case "$tag" in
      en) continue ;;
      zh-Hans) loc=zh_CN ;;
      zh-Hant) loc=zh_TW ;;
      *) loc=$(printf '%s' "$tag" | tr - _) ;;
    esac
    g=$(word desktop-generic-name "$tag")
    c=$(word setup-tagline "$tag")
    [ -z "$g" ] || printf 'GenericName[%s]=%s\n' "$loc" "$g"
    [ -z "$c" ] || printf 'Comment[%s]=%s\n' "$loc" "$c"
  done
}
