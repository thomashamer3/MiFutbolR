/*
 * Records the behavior of pure MiFutbolC functions as JSONL golden cases
 * (the "record" idea from rust-anything, without the tool).
 * tests/golden_c.rs replays them against the Rust port.
 *
 * Regenerate with scripts/c_golden/regen.sh, which links this harness against
 * the original function bodies extracted from MiFutbolC/utils.c.
 */
#include <stdio.h>

void html_escape_a(char *dest, size_t tam, const char *src);
void format_date_for_display(const char *input_date, char *output_buffer, int buffer_size);
void convert_display_date_to_storage(const char *display_date, char *storage_buffer,
                                     int buffer_size);

static void json_str(const char *s)
{
    putchar('"');
    for (const unsigned char *p = (const unsigned char *)s; *p; p++)
    {
        if (*p == '"' || *p == '\\')
        {
            printf("\\%c", *p);
        }
        else if (*p < 0x20)
        {
            printf("\\u%04x", *p);
        }
        else
        {
            putchar(*p);
        }
    }
    putchar('"');
}

static void emit(const char *fn, const char *input, const char *output)
{
    printf("{\"fn\":");
    json_str(fn);
    printf(",\"input\":");
    json_str(input);
    printf(",\"output\":");
    json_str(output);
    printf("}\n");
}

int main(int argc, char **argv)
{
    static const char *escape_inputs[] = {
        "", "plain", "a & b", "<script>alert(\"x\")</script>", "O'Neil",
        "Peñarol & Nacional", "&amp;", "\"'<>&",
    };
    static const char *display_inputs[] = {
        "2024-01-15", "1999-07-04", "2024-02-29", "2024-12-31 18:30", "2024-02-29 09:05:00",
    };
    static const char *storage_inputs[] = {
        "15/01/2024", "04/07/1999", "29/02/2024", "31/12/2024 18:30", "29/02/2024 09:05:00",
    };
    char out[512];

    printf("{\"meta\":{\"source\":\"MiFutbolC/utils.c\",\"commit\":");
    json_str(argc > 1 ? argv[1] : "unknown");
    printf("}}\n");

    for (size_t i = 0; i < sizeof escape_inputs / sizeof *escape_inputs; i++)
    {
        html_escape_a(out, sizeof out, escape_inputs[i]);
        emit("html_escape_a", escape_inputs[i], out);
    }
    for (size_t i = 0; i < sizeof display_inputs / sizeof *display_inputs; i++)
    {
        format_date_for_display(display_inputs[i], out, (int)sizeof out);
        emit("format_date_for_display", display_inputs[i], out);
    }
    for (size_t i = 0; i < sizeof storage_inputs / sizeof *storage_inputs; i++)
    {
        convert_display_date_to_storage(storage_inputs[i], out, (int)sizeof out);
        emit("convert_display_date_to_storage", storage_inputs[i], out);
    }
    return 0;
}
