# Builds and installs omorfos from source.
#
#   make                          the programs, optimised as a release is
#   make nightly                  the same, built in seconds after a change (see AGENTS.md)
#   sudo make install             what was built, into /usr/local and the system's places
#   sudo make install PROFILE=nightly
#   sudo make uninstall
#
# `install` copies what was built and builds nothing, so that nothing is
# built as root: build first, as yourself. PREFIX, DESTDIR and the
# directories below may be set on the command line, as a package does.

PROFILE ?= release
PREFIX ?= /usr/local
DESTDIR ?=
BINDIR ?= $(PREFIX)/bin
# Where login screens, the portal and systemd look, whatever the prefix.
DATADIR ?= /usr/share
SYSTEMD_USER_DIR ?= /usr/lib/systemd/user
PAM_DIR ?= /etc/pam.d
DOC_DIR ?= $(PREFIX)/share/doc/omorfos
MAN_DIR ?= $(PREFIX)/share/man
# Where each shell looks for what completes a command on Tab, under the
# prefix as under /usr.
BASH_COMPLETION_DIR ?= $(PREFIX)/share/bash-completion/completions
ZSH_COMPLETION_DIR ?= $(PREFIX)/share/zsh/site-functions
FISH_COMPLETION_DIR ?= $(PREFIX)/share/fish/vendor_completions.d
# Where the icon and the wallpapers go, which programs find through
# XDG_DATA_DIRS, /usr/local/share among them.
SHARE_DIR ?= $(PREFIX)/share

PROGRAMS = omorfos omorfos-hold omorfos-relay omorfosctl omorfos-panel omorfos-launcher omorfos-notifications \
	omorfos-screenshot omorfos-clipboard omorfos-recording omorfos-session omorfos-ask \
	omorfos-wallpaper omorfos-lock omorfos-tasks xdg-desktop-portal-omorfos
# What is installed: each program, and those built beside another, as
# omorfos-pinentry is beside omorfos-ask.
INSTALLED = $(PROGRAMS) omorfos-pinentry
PAM_SERVICES = omorfos-lock omorfos-lock-fingerprint omorfos-lock-key
BUILT = target/$(PROFILE)
# The pictures of the brand, drawn by omorfos-brand as omorfos is built.
PICTURES = $(BUILT)/share
# The wallpapers it draws, each dark and light, as omorfos_brand::DESIGNS
# has them.
WALLPAPERS = prism spill horizon facets ground
# The pointer it draws, as a cursor theme dark and another light.
POINTERS = omorfos-dark omorfos-light
# The licences CREDITS.md names, which go with every package: each is
# kept in LICENSES/ under the name of what it is the licence of, and is
# installed as LICENSE-pictures, LICENSE-space-grotesk and LICENSE-lucide.
# And those of the crates omorfos is built from, gathered by cargo-about.
LICENSED = pictures space-grotesk lucide
CRATES = $(BUILT)/LICENSE-crates

.PHONY: all nightly build install uninstall

all: build

nightly:
	$(MAKE) build PROFILE=nightly

# What "About" says the build is: nothing for a release, built at its tag or
# from a package's source with no git, where its version says it; else
# `nightly-` and the commit it was built from.
BUILD := $(shell git describe --exact-match --tags --match 'v*' HEAD >/dev/null 2>&1 \
	|| git rev-parse --short=8 HEAD 2>/dev/null | sed 's/^/nightly-/')

build:
	OMORFOS_BUILD=$(BUILD) cargo build --profile $(PROFILE) --locked $(addprefix -p ,$(PROGRAMS)) -p omorfos-brand
	$(MAKE) $(PICTURES).drawn $(CRATES)

# Gathered again only when the crates, or what is said of them, change.
$(CRATES): Cargo.lock packaging/about.toml packaging/about.hbs
	cargo about generate --workspace --all-features --frozen -c packaging/about.toml packaging/about.hbs -o "$@"

# Drawn again only when the program that draws them has changed.
$(PICTURES).drawn: $(BUILT)/omorfos-brand
	rm -rf "$(PICTURES)"
	"$(BUILT)/omorfos-brand" "$(PICTURES)"
	touch "$@"

install:
	@for program in $(INSTALLED); do \
		[ -x "$(BUILT)/$$program" ] || { \
			echo "$(BUILT)/$$program is not built: run make$(if $(filter nightly,$(PROFILE)), nightly,) first, as yourself" >&2; \
			exit 1; \
		}; \
	done
	@[ -e "$(PICTURES).drawn" ] || { echo "$(PICTURES) is not drawn: run make$(if $(filter nightly,$(PROFILE)), nightly,) first, as yourself" >&2; exit 1; }
	@[ -e "$(CRATES)" ] || { echo "$(CRATES) is not gathered: run make$(if $(filter nightly,$(PROFILE)), nightly,) first, as yourself" >&2; exit 1; }
	install -d "$(DESTDIR)$(BINDIR)"
	install -m755 $(addprefix $(BUILT)/,$(INSTALLED)) "$(DESTDIR)$(BINDIR)/"
	install -Dm644 packaging/omorfos.desktop "$(DESTDIR)$(DATADIR)/wayland-sessions/omorfos.desktop"
	install -Dm644 packaging/omorfos-tasks.desktop "$(DESTDIR)$(DATADIR)/applications/omorfos-tasks.desktop"
	install -Dm644 packaging/omorfos.portal "$(DESTDIR)$(DATADIR)/xdg-desktop-portal/portals/omorfos.portal"
	install -Dm644 packaging/omorfos-portals.conf "$(DESTDIR)$(DATADIR)/xdg-desktop-portal/omorfos-portals.conf"
	install -Dm644 packaging/omorfos-session.target "$(DESTDIR)$(SYSTEMD_USER_DIR)/omorfos-session.target"
	install -Dm644 README.md "$(DESTDIR)$(DOC_DIR)/README.md"
	install -Dm644 docs/guide/*.md -t "$(DESTDIR)$(DOC_DIR)/guide/"
	install -Dm644 crates/omorfos-config/src/default.css "$(DESTDIR)$(DOC_DIR)/theme.css"
	install -Dm644 man/*.1 -t "$(DESTDIR)$(MAN_DIR)/man1/"
	install -Dm644 man/*.5 -t "$(DESTDIR)$(MAN_DIR)/man5/"
	install -Dm644 completions/bash/* -t "$(DESTDIR)$(BASH_COMPLETION_DIR)/"
	install -Dm644 completions/zsh/_* -t "$(DESTDIR)$(ZSH_COMPLETION_DIR)/"
	install -Dm644 completions/fish/*.fish -t "$(DESTDIR)$(FISH_COMPLETION_DIR)/"
	install -Dm644 LICENSE $(CRATES) -t "$(DESTDIR)$(DOC_DIR)/"
	for of in $(LICENSED); do install -Dm644 "LICENSES/$$of" "$(DESTDIR)$(DOC_DIR)/LICENSE-$$of"; done
	cd "$(PICTURES)" && find icons backgrounds -type f -exec install -Dm644 {} "$(DESTDIR)$(SHARE_DIR)/{}" \;
	@# The older names of the pointer's shapes, which are links to them.
	cd "$(PICTURES)" && find icons -type l -exec sh -c 'ln -sfn "$$(readlink "$$1")" "$$2/$$1"' link {} "$(DESTDIR)$(SHARE_DIR)" \;
	@# The PAM services are the system's once installed, and an
	@# administrator's changes to them are kept.
	@for service in $(PAM_SERVICES); do \
		if [ -e "$(DESTDIR)$(PAM_DIR)/$$service" ]; then \
			echo "kept $(DESTDIR)$(PAM_DIR)/$$service, which is already there"; \
		else \
			echo "install -Dm644 packaging/pam/$$service $(DESTDIR)$(PAM_DIR)/$$service"; \
			install -Dm644 "packaging/pam/$$service" "$(DESTDIR)$(PAM_DIR)/$$service"; \
		fi; \
	done

uninstall:
	rm -f $(addprefix "$(DESTDIR)$(BINDIR)/,$(addsuffix ",$(INSTALLED)))
	rm -f "$(DESTDIR)$(DATADIR)/wayland-sessions/omorfos.desktop"
	rm -f "$(DESTDIR)$(DATADIR)/applications/omorfos-tasks.desktop"
	rm -f "$(DESTDIR)$(DATADIR)/xdg-desktop-portal/portals/omorfos.portal"
	rm -f "$(DESTDIR)$(DATADIR)/xdg-desktop-portal/omorfos-portals.conf"
	rm -f "$(DESTDIR)$(SYSTEMD_USER_DIR)/omorfos-session.target"
	rm -f "$(DESTDIR)$(DOC_DIR)/README.md" "$(DESTDIR)$(DOC_DIR)/theme.css"
	rm -f $(foreach page,$(notdir $(wildcard docs/guide/*.md)),"$(DESTDIR)$(DOC_DIR)/guide/$(page)")
	rm -f "$(DESTDIR)$(DOC_DIR)/LICENSE" "$(DESTDIR)$(DOC_DIR)/LICENSE-crates"
	rm -f $(foreach of,$(LICENSED),"$(DESTDIR)$(DOC_DIR)/LICENSE-$(of)")
	rm -f $(foreach page,$(notdir $(wildcard man/*.1)),"$(DESTDIR)$(MAN_DIR)/man1/$(page)")
	rm -f $(foreach page,$(notdir $(wildcard man/*.5)),"$(DESTDIR)$(MAN_DIR)/man5/$(page)")
	rm -f $(foreach script,$(notdir $(wildcard completions/bash/*)),"$(DESTDIR)$(BASH_COMPLETION_DIR)/$(script)")
	rm -f $(foreach script,$(notdir $(wildcard completions/zsh/_*)),"$(DESTDIR)$(ZSH_COMPLETION_DIR)/$(script)")
	rm -f $(foreach script,$(notdir $(wildcard completions/fish/*.fish)),"$(DESTDIR)$(FISH_COMPLETION_DIR)/$(script)")
	rm -f "$(DESTDIR)$(SHARE_DIR)"/icons/hicolor/*/apps/omorfos.png "$(DESTDIR)$(SHARE_DIR)"/icons/hicolor/*/apps/omorfos.svg "$(DESTDIR)$(SHARE_DIR)"/icons/hicolor/*/apps/omorfos-symbolic.svg
	rm -f $(foreach w,$(WALLPAPERS),"$(DESTDIR)$(SHARE_DIR)/backgrounds/omorfos/$(w)-dark.png" "$(DESTDIR)$(SHARE_DIR)/backgrounds/omorfos/$(w)-light.png")
	rm -rf $(foreach p,$(POINTERS),"$(DESTDIR)$(SHARE_DIR)/icons/$(p)")
	@# Left if there is anything else in it, as a wallpaper someone put there.
	-rmdir "$(DESTDIR)$(SHARE_DIR)/backgrounds/omorfos" 2>/dev/null
	@echo "The PAM services in $(DESTDIR)$(PAM_DIR) are left, as an administrator may have changed them: $(PAM_SERVICES)"
