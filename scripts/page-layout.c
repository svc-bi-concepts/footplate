/*
 * The layout check of the Linux page cage proof (design footplate-fpfs,
 * section 3.2): the sizes and offsets of the structs src/wpe.rs copies, as
 * the installed GLib and WPE 2.54 headers have them, and GObject's own
 * sizes of WPE's types at run time, in the order and words of
 * `footplate --page-layout`. scripts/test-page-cage-linux.sh compiles this
 * against the system's headers, runs it and compares the two outputs: a
 * copy that differs from its header is memory corruption, so the proof
 * fails on it. A WPE type's instance is compared by GObject's query alone,
 * since WebKit's type macro adds a private pointer past what its header
 * names; footplate adds no field to it.
 *
 *   cc page-layout.c $(pkg-config --cflags --libs wpe-platform-2.0) -o page-layout
 */
#include <stddef.h>
#include <stdio.h>
#include <glib-object.h>
#include <wpe/wpe-platform.h>

#define SIZE(what, type) printf("%s size %zu\n", what, sizeof(type))
#define AT(what, type, field) printf("%s.%s %zu\n", what, #field, offsetof(type, field))

static void queried(const char *class_name, const char *instance_name, GType type)
{
    GTypeQuery query;
    g_type_query(type, &query);
    printf("%s class_size %u\n", class_name, query.class_size);
    printf("%s instance_size %u\n", instance_name, query.instance_size);
}

int main(void)
{
    SIZE("GObject", GObject);
    SIZE("GObjectClass", GObjectClass);
    AT("GObjectClass", GObjectClass, constructed);
    SIZE("GTypeInfo", GTypeInfo);
    AT("GTypeInfo", GTypeInfo, class_init);
    AT("GTypeInfo", GTypeInfo, instance_size);
    AT("GTypeInfo", GTypeInfo, value_table);
    SIZE("GTypeQuery", GTypeQuery);
    AT("GTypeQuery", GTypeQuery, instance_size);
    AT("GError", GError, message);

    SIZE("WPEDisplayClass", WPEDisplayClass);
    queried("WPEDisplayClass", "WPEDisplay", wpe_display_get_type());
    AT("WPEDisplayClass", WPEDisplayClass, connect);
    AT("WPEDisplayClass", WPEDisplayClass, create_view);
    AT("WPEDisplayClass", WPEDisplayClass, get_keymap);
    AT("WPEDisplayClass", WPEDisplayClass, get_clipboard);
    AT("WPEDisplayClass", WPEDisplayClass, create_input_method_context);

    SIZE("WPEViewClass", WPEViewClass);
    queried("WPEViewClass", "WPEView", wpe_view_get_type());
    AT("WPEViewClass", WPEViewClass, render_buffer);
    AT("WPEViewClass", WPEViewClass, set_cursor_from_name);

    SIZE("WPEToplevelClass", WPEToplevelClass);
    queried("WPEToplevelClass", "WPEToplevel", wpe_toplevel_get_type());

    SIZE("WPEInputMethodContextClass", WPEInputMethodContextClass);
    queried("WPEInputMethodContextClass", "WPEInputMethodContext", wpe_input_method_context_get_type());
    return 0;
}
