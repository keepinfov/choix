self:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.choix;
  tomlFormat = pkgs.formats.toml { };
  configFile = tomlFormat.generate "choix-config.toml" {
    profiles = lib.mapAttrs (_: p: {
      inherit (p) question remember;
      options = map (o: { inherit (o) label exec; }) p.options;
    }) cfg.profiles;
  };
in
{
  options.programs.choix = {
    enable = lib.mkEnableOption "choix - configurable GTK chooser";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      description = "The choix package to use.";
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
          remember = lib.mkOption {
            type = lib.types.bool;
            default = true;
            description = "Offer to remember the choice per key.";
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
              };
            });
          };
        };
      });
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages = [ cfg.package ];
    environment.etc."choix/config.toml".source = configFile;
  };
}
