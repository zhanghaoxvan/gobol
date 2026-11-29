/*
 * attr.h — Runtime metadata registry for custom attributes.
 *
 * The compiler emits gobol_attr_register() calls in the program prologue
 * for every declaration carrying attributes (built-in and custom alike);
 * Gobol code reads them back via builtins::gobol_attr_query.
 *
 * Value format: the attribute's primary value, or the named arguments
 * serialized as "key1=value1;key2=value2" when only key/value pairs are
 * present. Empty string when the attribute carries no arguments.
 */
#ifndef GOBOL_RT_ATTR_H
#define GOBOL_RT_ATTR_H

/* Register metadata for `owner` (function name, e.g. "Vec::push").
 * Copies are made of all strings. */
void gobol_attr_register(const char *owner, const char *name, const char *value);

/* Look up the attribute `name` registered for `owner`; returns the stored
 * value, or "" when absent. */
const char *gobol_attr_query(const char *owner, const char *name);

#endif /* GOBOL_RT_ATTR_H */
