# Incog shell helpers — copy to ~/.config/fish/conf.d/incog.fish

function incognito
    command incog --temporary $argv
end

function incog-profile
    if test (count $argv) -lt 1
        echo "usage: incog-profile NAME [incog args...]" >&2
        return 2
    end
    set -l name $argv[1]
    set -e argv[1]
    command incog --profile $name $argv
end

function incog-run
    command incog run -- $argv
end

function incog-integrations
    command incog integrations list
end
# Ctrl+Alt+I: session menu (terminals send it as Esc Tab).
function incog-pick
    set -l cmd (command incog pick --print); or return
    commandline -r -- $cmd
    commandline -f execute
end
bind \e\t incog-pick
