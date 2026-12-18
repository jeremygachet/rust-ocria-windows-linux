#!/usr/bin/env bash
# Builds the package that an organisation's administrator needs to deploy the Claude plugin.
# Usage: tools/package-plugin.sh [marketplace-name]   (from committed files; output in dist/)
set -euo pipefail
cd "$(dirname "$0")/.."
name="${1:-company-plugins}"
[[ "$name" =~ ^[a-z0-9]+(-[a-z0-9]+)*$ ]] || { echo "marketplace name: lowercase letters, digits and dashes" >&2; exit 2; }
[[ -z "$(git status --porcelain -- plugins docs/admin tools)" ]] || { echo "commit the changes in plugins/, docs/admin/ and tools/ first" >&2; exit 1; }

version=$(git show HEAD:plugins/ocria-nano/.claude-plugin/plugin.json | node -p 'JSON.parse(require("fs").readFileSync(0, "utf8")).version')
package="ocria-nano-plugin-$version-$name"
out="dist/$package"
[[ ! -e "$out" && ! -e "$out.zip" ]] || { echo "$out already exists: move or delete it first" >&2; exit 1; }
mkdir -p "$out/marketplace/.claude-plugin"

# `git archive` takes committed files only: no node_modules, no local file.
git -c core.autocrlf=false archive HEAD plugins/ocria-nano | tar -x -C "$out/marketplace"
git show HEAD:.claude-plugin/marketplace.json | node -e '
  const m = JSON.parse(require("fs").readFileSync(0, "utf8"));
  m.name = m.owner.name = process.argv[1];
  m.description = "Claude Code plugins of the organisation.";
  console.log(JSON.stringify(m, null, 2));' "$name" > "$out/marketplace/.claude-plugin/marketplace.json"

guide() { git show "HEAD:docs/admin/$1.md" | sed "s/company-plugins/$name/g"; }
for g in guide-admin.fr admin-guide.en; do
  {
    printf '<!DOCTYPE html>\n<html lang="%s">\n<head>\n<meta charset="utf-8">\n<meta name="viewport" content="width=device-width, initial-scale=1">\n<title>%s</title>\n<style>\n' "${g##*.}" "$(guide "$g" | sed -n '1s/^# //p')"
    cat tools/guide.css
    printf '</style>\n</head>\n<body>\n<main>\n'
    guide "$g" | npx --yes marked@15.0.7 --gfm
    printf '</main>\n</body>\n</html>\n'
  } > "$out/$g.html"
done
# The example is the JSON block of the guide, so that the two cannot differ.
guide admin-guide.en | sed -n '/^```json$/,/^```$/{/^```/!p}' > "$out/managed-settings.example.json"
node -e 'JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"))' "$out/managed-settings.example.json"
(cd "$out" && find . -type f ! -name SHA256SUMS -print0 | LC_ALL=C sort -z | xargs -0 sha256sum > SHA256SUMS)
cd dist
if command -v zip > /dev/null; then zip -qr "$package.zip" "$package"
else "${SYSTEMROOT:?install zip}/System32/tar.exe" -a -cf "$package.zip" "$package"; fi
echo "$out.zip"
