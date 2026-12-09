from libspec import Constraint


class PackagingTomlsValid(Constraint):
    """CONSTRAINT-ID: CON-WD01

    Every `packaging/*.toml` parses, has no `scripts` or `maintainer` key
    (the maintainer comes from the DEB_MAINTAINER repository variable), and
    every `files` entry has a `src` that is the word binary (or asset) or a
    path, relative to the toml file as mkdeb reads it, that exists, and a
    `dst` under usr/.
    ENFORCEMENT (reconcile.py): packaging.valid is true.
    """
    constraint_id = "CON-WD01"
    enforcement_logic = "{{ packaging.valid }}"


class ExampleConfigCompiledIn(Constraint):
    """CONSTRAINT-ID: CON-WD02

    The example config is compiled into the binary (WMDEB-002):
    `include_str!` of config.example.toml appears in src/.
    ENFORCEMENT (reconcile.py): example_config.compiled_in is true.
    """
    constraint_id = "CON-WD02"
    enforcement_logic = "{{ example_config.compiled_in }}"


class LeanDebDeclaresNoPackages(Constraint):
    """CONSTRAINT-ID: CON-WD03

    `packaging/deb.toml` (the tetron-wm package) declares no `depends` and
    no `recommends`, so `apt install tetron-wm` pulls in nothing beyond what
    the binary links (WMDEB-006). Tools belong in `suggests`, or in the
    tetron-wm-desktop metapackage.
    ENFORCEMENT (reconcile.py): lean_deb.ok is true.
    """
    constraint_id = "CON-WD03"
    enforcement_logic = "{{ lean_deb.ok }}"


class DesktopIsAMetapackageOnTetronWm(Constraint):
    """CONSTRAINT-ID: CON-WD04

    `packaging/desktop.toml` is a metapackage (no files entry with src
    binary or asset) and its depends names tetron-wm (WMDEB-007); no other
    metapackage toml is in `packaging/` (tetron-appstore builds
    tetron-wm-essentials, -recommended and -extras, WMDEB-009 to WMDEB-011).
    ENFORCEMENT (reconcile.py): desktop_deb.ok is true.
    """
    constraint_id = "CON-WD04"
    enforcement_logic = "{{ desktop_deb.ok }}"


class SuiteAppListGenerated(Constraint):
    """CONSTRAINT-ID: CON-WD05

    The recommends array of `packaging/desktop.toml` equals the recommends
    of the tetron-wm-tools collection (desktop in older catalogs) in the
    catalog tetron-wm is built with, less the names it Depends on
    (tetron-appstore's `assets/catalog.json` at the commit Cargo.lock pins,
    WMINST-001), in order, so a tetron-wm-tools change that did not
    reach the deb fails the gate. The bundled tetron-wm-startpage helper's
    tests pass.
    ENFORCEMENT (reconcile.py): suite_apps.current is true.
    """
    constraint_id = "CON-WD05"
    enforcement_logic = "{{ suite_apps.current }}"


class NoPlanningNotesInCommittedFiles(Constraint):
    """CONSTRAINT-ID: CON-WD06

    Committed files explain the code; decisions, who made them, dates and
    plans belong in the private planning notes and the changelog. So no
    tracked file outside an allowlist (the changelog, lock files, generated
    catalogs, license text, .gitignore, the agent guide) names the
    project owner by the uppercase placeholder, points into the private
    planning directory, or carries a date in a comment; files under spec/
    carry no date at all.
    ENFORCEMENT (reconcile.py): planning_notes.count equals 0.
    """
    constraint_id = "CON-WD06"
    enforcement_logic = "{{ planning_notes.count == 0 }}"


class ParityTable(Constraint):
    """CONSTRAINT-ID: CON-WD08

    `packaging/parity.toml` has a row for every `# ── Step N:` of
    `install-tetron-wm-suite.sh`, and each row says where the same result
    comes from as a deb, on the TetronOS Desktop ISO and in-app, or
    "none: <why>" for a deliberate difference; a unit a row expects on the
    ISO is one tetron-wm-desktop ships. A new script step without a row, or
    a row for a step that is gone, fails the gate.
    ENFORCEMENT (reconcile.py): parity.ok is true.
    """
    constraint_id = "CON-WD08"
    enforcement_logic = "{{ parity.ok }}"


class SuiteGitDepsPinned(Constraint):
    """CONSTRAINT-ID: CON-WD09

    Every git dependency in `Cargo.toml` on a `github.com/tetronos/`
    repository has a `tag` (WMDEP-001), and the `tetron-proto` tag has the
    same minor as tetron-wm's own version.
    ENFORCEMENT (reconcile.py): suite_deps.ok is true.
    """
    constraint_id = "CON-WD09"
    enforcement_logic = "{{ suite_deps.ok }}"


class NoFixedUsrPaths(Constraint):
    """CONSTRAINT-ID: CON-WD10

    Non-test Rust code (before a file's `#[cfg(test)]`) has no string with a
    fixed /usr, /sbin or /var/lib/dpkg path outside the allowlist in
    reconcile.py (WMNIX-008). Programs are found on PATH and shared data in
    the XDG data directories through src/paths.rs.
    ENFORCEMENT (reconcile.py): fixed_paths.count is 0.
    """
    constraint_id = "CON-WD10"
    enforcement_logic = "{{ fixed_paths.count == 0 }}"
