# MyEnv CLI Auto-Switch Hook (Windows Git Bash)
# Reads <DataDir>\.myenv-allowlist.json via cygpath -u and restores _MYENV_ORIG_PATH on cd out.
_MYENV_DATA_DIR_WIN='{{MYENV_DATA_DIR}}'

_myenv_resolve_safe_dir() {
    local candidate="$1"
    local allowed_root="$2"
    local resolved
    [ -z "$candidate" ] || [ -z "$allowed_root" ] && return 1
    [ -L "$candidate" ] && return 1
    [ -d "$candidate" ] || return 1
    resolved="$(cd -P "$candidate" 2>/dev/null && pwd -P)" || return 1
    case "$resolved" in
        ""|*:*|*$'\n'*|*$'\r'*) return 1 ;;
        "${allowed_root}/"*) printf '%s\n' "$resolved"; return 0 ;;
        *) return 1 ;;
    esac
}

_myenv_parse_project_env() {
    local myenv_file="$1"
    awk '
    BEGIN {
        allow_ok = 0
        in_str = 0
        esc = 0
        depth = 0
        in_env = 0
        env_depth = 0
        expect_val = 0
        cur_key = ""
        expect_env_val = 0
        env_key = ""
        tok = ""
        n_pairs = 0
    }
    function flush_non_string_token(t) {
        gsub(/^[[:space:]]+|[[:space:]]+$/, "", t)
        if (t == "") return
        if (depth == 1 && expect_val && cur_key == "allow") {
            if (t == "true") allow_ok = 1
            expect_val = 0
            cur_key = ""
        } else if (depth == 1 && expect_val) {
            expect_val = 0
            cur_key = ""
        } else if (in_env && depth == env_depth && expect_env_val) {
            expect_env_val = 0
            env_key = ""
        }
    }
    {
        line = $0
        len = length(line)
        for (i = 1; i <= len; i++) {
            c = substr(line, i, 1)
            if (in_str) {
                if (esc) {
                    str_val = str_val "\\" c
                    esc = 0
                } else if (c == "\\") {
                    esc = 1
                } else if (c == "\"") {
                    in_str = 0
                    if (in_env && depth == env_depth) {
                        if (expect_env_val) {
                            n_pairs++
                            pair_k[n_pairs] = env_key
                            pair_v[n_pairs] = str_val
                            expect_env_val = 0
                            env_key = ""
                        } else {
                            env_key = str_val
                        }
                    } else if (depth == 1) {
                        if (expect_val) {
                            expect_val = 0
                            cur_key = ""
                        } else {
                            cur_key = str_val
                        }
                    }
                    str_val = ""
                } else {
                    str_val = str_val c
                }
                continue
            }

            if (c == "\"") {
                flush_non_string_token(tok)
                tok = ""
                in_str = 1
                str_val = ""
                continue
            }
            if (c == "{") {
                flush_non_string_token(tok)
                tok = ""
                depth++
                if (depth == 2 && expect_val && cur_key == "env") {
                    in_env = 1
                    env_depth = depth
                    expect_val = 0
                    cur_key = ""
                    expect_env_val = 0
                    env_key = ""
                }
                continue
            }
            if (c == "}") {
                flush_non_string_token(tok)
                tok = ""
                if (in_env && depth == env_depth) {
                    in_env = 0
                    env_depth = 0
                    expect_env_val = 0
                    env_key = ""
                }
                if (depth > 0) depth--
                if (depth == 1) {
                    expect_val = 0
                    cur_key = ""
                }
                continue
            }
            if (c == "[") {
                flush_non_string_token(tok)
                tok = ""
                depth++
                continue
            }
            if (c == "]") {
                flush_non_string_token(tok)
                tok = ""
                if (depth > 0) depth--
                if (depth == 1) {
                    expect_val = 0
                    cur_key = ""
                }
                continue
            }
            if (c == ":") {
                flush_non_string_token(tok)
                tok = ""
                if (in_env && depth == env_depth && env_key != "") {
                    expect_env_val = 1
                } else if (depth == 1 && cur_key != "") {
                    expect_val = 1
                }
                continue
            }
            if (c == ",") {
                flush_non_string_token(tok)
                tok = ""
                if (in_env && depth == env_depth) {
                    expect_env_val = 0
                    env_key = ""
                } else if (depth == 1) {
                    expect_val = 0
                    cur_key = ""
                }
                continue
            }
            tok = tok c
        }
        flush_non_string_token(tok)
        tok = ""
    }
    END {
        if (!allow_ok) exit 0
        for (j = 1; j <= n_pairs; j++) {
            print pair_k[j] "=" pair_v[j]
        }
    }
    ' "$myenv_file"
}

myenv_autoload() {
    local data_dir allowlist_file current_dir matched_dir myenv_file
    local env_root services_root
    if [ -z "${_MYENV_ORIG_PATH+x}" ]; then
        _MYENV_ORIG_PATH="$PATH"
    fi

    if command -v cygpath >/dev/null 2>&1; then
        data_dir="$(cygpath -u "$_MYENV_DATA_DIR_WIN")"
    else
        data_dir="$_MYENV_DATA_DIR_WIN"
    fi

    allowlist_file="$data_dir/.myenv-allowlist.json"
    current_dir="$(pwd -P 2>/dev/null || pwd)"
    if [ "${_MYENV_LAST_DIR:-}" = "$current_dir" ]; then
        return 0
    fi
    _MYENV_LAST_DIR="$current_dir"

    # Always restore original PATH first when switching directories
    export PATH="$_MYENV_ORIG_PATH"

    if [ ! -f "$allowlist_file" ]; then
        return 0
    fi

    matched_dir=""
    while IFS= read -r raw_path; do
        [ -z "$raw_path" ] && continue
        local posix_allowed
        if command -v cygpath >/dev/null 2>&1; then
            posix_allowed="$(cygpath -u "$raw_path")"
        else
            posix_allowed="$raw_path"
        fi
        posix_allowed="${posix_allowed%/}"
        case "$current_dir" in
            "$posix_allowed"|"$posix_allowed"/*)
                if [ -f "$posix_allowed/.myenv" ]; then
                    matched_dir="$posix_allowed"
                    break
                fi
                ;;
        esac
    done < <(grep -oE '"path"[[:space:]]*:[[:space:]]*"[^"]+"' "$allowlist_file" | sed -E 's/.*"path"[[:space:]]*:[[:space:]]*"([^"]+)".*/\1/; s/\\\\/\\/g')

    if [ -z "$matched_dir" ]; then
        return 0
    fi

    myenv_file="$matched_dir/.myenv"
    if [ ! -f "$myenv_file" ] || [ -L "$myenv_file" ]; then
        return 0
    fi

    env_root=""
    services_root=""
    if [ -d "$data_dir/env" ] && [ ! -L "$data_dir/env" ]; then
        env_root="$(cd -P "$data_dir/env" 2>/dev/null && pwd -P)"
    fi
    if [ -d "$data_dir/services" ] && [ ! -L "$data_dir/services" ]; then
        services_root="$(cd -P "$data_dir/services" 2>/dev/null && pwd -P)"
    fi

    local extra_path=""
    while IFS='=' read -r tool ver; do
        # Strictly validate tool and version identifiers (no traversal, no leading '.' or '-')
        case "$tool" in
            ""|*[!A-Za-z0-9_-]*) continue ;;
        esac
        [ "${#tool}" -gt 64 ] && continue
        case "$ver" in
            ""|.*|-*|*..*|*[!A-Za-z0-9._-]*) continue ;;
        esac
        [ "${#ver}" -gt 64 ] && continue

        local safe_dir=""
        if [ -n "$env_root" ] && safe_dir="$(_myenv_resolve_safe_dir "$data_dir/env/${tool}-${ver}" "$env_root")"; then
            extra_path="${extra_path:+$extra_path:}$safe_dir"
        elif [ -n "$services_root" ] && safe_dir="$(_myenv_resolve_safe_dir "$data_dir/services/${tool}/${ver}/bin" "$services_root")"; then
            extra_path="${extra_path:+$extra_path:}$safe_dir"
        elif [ -n "$services_root" ] && safe_dir="$(_myenv_resolve_safe_dir "$data_dir/services/${tool}/${ver}" "$services_root")"; then
            extra_path="${extra_path:+$extra_path:}$safe_dir"
        fi
    done < <(_myenv_parse_project_env "$myenv_file")

    if [ -n "$extra_path" ]; then
        export PATH="$extra_path:$_MYENV_ORIG_PATH"
    fi
}

case ";${PROMPT_COMMAND:-};" in
    *";myenv_autoload;"*) ;;
    *)
        if [ -n "${PROMPT_COMMAND:-}" ]; then
            PROMPT_COMMAND="myenv_autoload; ${PROMPT_COMMAND}"
        else
            PROMPT_COMMAND="myenv_autoload"
        fi
        ;;
esac
