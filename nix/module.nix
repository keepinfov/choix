self:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.choix;
  tomlFormat = pkgs.formats.toml { };
  configFile = tomlFormat.generate "choix-config.toml" ({
    profiles = lib.mapAttrs (_: p: {
      inherit (p) question remember;
      layout =
        if p.layout.mode == "adaptive" then {
          mode = "adaptive";
          max_columns = p.layout.maxColumns;
        } else {
          mode = "rows";
          inherit (p.layout) rows;
        };
      toggles = map (t: { inherit (t) label env; default = t.default; }) p.toggles;
      options = map (o: { inherit (o) label exec; suggested = o.suggested; }) p.options;
    } // lib.optionalAttrs (p.image != null) {
      image = p.image;
    } // lib.optionalAttrs (p.css != null) {
      css = p.css;
    } // lib.optionalAttrs (p.cssFile != null) {
      css_file = toString p.cssFile;
    }) cfg.profiles;
  } // lib.optionalAttrs (cfg.css != null) {
    css = cfg.css;
  } // lib.optionalAttrs (cfg.cssFile != null) {
    css_file = toString cfg.cssFile;
  });
  profileAssertions = lib.concatLists (lib.mapAttrsToList (name: profile:
    let
      rowOptionCount = lib.foldl' builtins.add 0 profile.layout.rows;
      optionCount = builtins.length profile.options;
    in [
      {
        assertion = profile.layout.mode != "adaptive" || profile.layout.rows == [ ];
        message = "programs.choix.profiles.${name}: layout.rows is only valid in rows mode";
      }
      {
        assertion = profile.layout.mode != "rows" || profile.layout.rows != [ ];
        message = "programs.choix.profiles.${name}: rows layout must contain at least one row";
      }
      {
        assertion = profile.layout.mode != "rows" || rowOptionCount == optionCount;
        message = "programs.choix.profiles.${name}: layout rows cover ${toString rowOptionCount} options, but the profile defines ${toString optionCount}";
      }
    ]) cfg.profiles);
in
{
  options.programs.choix = {
    enable = lib.mkEnableOption "choix - configurable GTK chooser";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      description = "The choix package to use.";
    };

    css = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = "Inline CSS applied to the chooser UI (dialogs and panel).";
    };

    cssFile = lib.mkOption {
      type = lib.types.nullOr lib.types.path;
      default = null;
      description = "Path to a CSS file applied after `css`.";
    };

    profiles = lib.mkOption {
      default = { };
      description = ''
        Named chooser profiles. Each profile is one question with a set of options;
        every option runs a command template with %CMD% (the passed command),
        %APP% and %KEY% substituted.
      '';
      type = lib.types.attrsOf (lib.types.submodule {
        options = {
          question = lib.mkOption {
            type = lib.types.str;
            example = "Route %APP% through:";
            description = "Prompt shown in the dialog. %APP%/%KEY% are substituted.";
          };
          image = lib.mkOption {
            type = lib.types.nullOr lib.types.str;
            default = null;
            description = "Optional picture (e.g. a logo) shown above the question.";
          };
          css = lib.mkOption {
            type = lib.types.nullOr lib.types.str;
            default = null;
            description = "Per-profile inline CSS, applied after the global css.";
          };
          cssFile = lib.mkOption {
            type = lib.types.nullOr lib.types.path;
            default = null;
            description = "Per-profile CSS file, applied after css.";
          };
          remember = lib.mkOption {
            type = lib.types.bool;
            default = true;
            description = "Offer to remember the choice per key.";
          };
          layout = lib.mkOption {
            default = { };
            description = "Adaptive or explicitly row-based option button layout.";
            type = lib.types.submodule {
              options = {
                mode = lib.mkOption {
                  type = lib.types.enum [ "adaptive" "rows" ];
                  default = "adaptive";
                  description = "Lay out options automatically or using explicit row sizes.";
                };
                maxColumns = lib.mkOption {
                  type = lib.types.ints.positive;
                  default = 2;
                  description = "Maximum buttons per row in adaptive mode.";
                };
                rows = lib.mkOption {
                  type = lib.types.listOf lib.types.ints.positive;
                  default = [ ];
                  example = [ 2 1 ];
                  description = "Sequential option counts for each row in rows mode.";
                };
              };
            };
          };
          options = lib.mkOption {
            description = "The selectable options.";
            type = lib.types.listOf (lib.types.submodule {
              options = {
                label = lib.mkOption {
                  type = lib.types.str;
                  description = "Button label.";
                };
                exec = lib.mkOption {
                  type = lib.types.str;
                  example = "route-proxy-exec %CMD%";
                  description = "Command template run on selection. %CMD%/%APP%/%KEY% substituted.";
                };
                suggested = lib.mkOption {
                  type = lib.types.bool;
                  default = false;
                  description = "Show the option as the suggested (accent) action.";
                };
              };
            });
          };
          toggles = lib.mkOption {
            default = [ ];
            description = ''
              Optional checkboxes shown above the options. Every checked toggle
              prefixes the run command with its env assignment (e.g. FOO=1).
            '';
            type = lib.types.listOf (lib.types.submodule {
              options = {
                label = lib.mkOption {
                  type = lib.types.str;
                  description = "Checkbox label.";
                };
                env = lib.mkOption {
                  type = lib.types.str;
                  example = "MANGOHUD=1";
                  description = "Environment assignment(s) prefixed to the command when checked.";
                };
                default = lib.mkOption {
                  type = lib.types.bool;
                  default = false;
                  description = "Whether the checkbox starts checked.";
                };
              };
            });
          };
        };
      });
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = profileAssertions;
    environment.systemPackages = [ cfg.package ];
    environment.etc."choix/config.toml".source = configFile;
  };
}
