/*
 * attr.c — Runtime metadata registry for custom attributes.
 *
 * The compiler emits gobol_attr_register() calls in the program prologue
 * for every declaration carrying attributes (built-in and custom alike);
 * Gobol code reads them back via builtins::gobol_attr_query.
 */
#include "attr.h"
#include <stdlib.h>
#include <string.h>

typedef struct AttrEntry {
    char *owner;
    char *name;
    char *value;
    struct AttrEntry *next;
} AttrEntry;

static AttrEntry *attr_head = NULL;

static char *attr_strdup(const char *s) {
    size_t n = strlen(s) + 1;
    char *copy = (char *)malloc(n);
    if (copy) {
        memcpy(copy, s, n);
    }
    return copy;
}

void gobol_attr_register(const char *owner, const char *name, const char *value) {
    if (!owner || !name) return;
    AttrEntry *e = (AttrEntry *)malloc(sizeof(AttrEntry));
    if (!e) return;
    e->owner = attr_strdup(owner);
    e->name = attr_strdup(name);
    e->value = attr_strdup(value ? value : "");
    if (!e->owner || !e->name || !e->value) {
        free(e->owner);
        free(e->name);
        free(e->value);
        free(e);
        return;
    }
    e->next = attr_head;
    attr_head = e;
}

const char *gobol_attr_query(const char *owner, const char *name) {
    for (AttrEntry *e = attr_head; e; e = e->next) {
        if (strcmp(e->owner, owner) == 0 && strcmp(e->name, name) == 0) {
            return e->value;
        }
    }
    return "";
}
