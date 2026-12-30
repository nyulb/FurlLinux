package io.github.nyulb.furl

import java.text.Normalizer

private val folded = CharArray(1 shl 16)
/** Lower case without accents. Letter by letter, so that places in the text stay the same. */
fun fold(c: Char): Char {
    if (c < '\u0080') return if (c in 'A'..'Z') c + 32 else c
    // whoever comes first works it out, and all come to the same
    if (folded[c.code] == '\u0000') folded[c.code] = if (c.isSurrogate()) c else Normalizer.normalize(c.toString(), Normalizer.Form.NFD)[0].lowercaseChar()
    return folded[c.code]
}

/**
 * What was typed into the search field, understood as in the app for the PC (`names.rs`). Several words must all match; * and ? are wildcards for the whole name; a slash makes a word match against the
 * path instead of the name; quotes keep words with spaces together.
 */
class Query(typed: String) {
    private class Word(val text: String) {
        val wildcard = text.any { it == '*' || it == '?' }
        val path = '/' in text
    }
    private val words = ArrayList<Word>()
    init {
        var rest = typed.trimStart(' ')
        while (rest.isNotEmpty()) {
            val quoted = rest[0] == '"'
            if (quoted) rest = rest.substring(1)
            val end = rest.indexOf(if (quoted) '"' else ' ').let { if (it < 0) rest.length else it }
            val word = rest.substring(0, end).map { if (it == '\\') '/' else fold(it) }.joinToString("")
            if (word.isNotEmpty()) words += Word(word)
            rest = rest.drop(end + 1).trimStart(' ')
        }
    }
    val isEmpty get() = words.isEmpty()

    fun matches(path: String, nameAt: Int) = words.all { w ->
        val from = if (w.path) 0 else nameAt
        if (w.wildcard) fits(path, from, w.text) else find(path, from, w.text) >= 0
    }
    /** Where the first plain word occurs in a name, to show that. */
    fun highlight(name: String): IntRange? = words.filter { !it.wildcard && !it.path }.firstNotNullOfOrNull { w -> find(name, 0, w.text).takeIf { it >= 0 }?.let { it until it + w.text.length } }

    private fun find(text: String, from: Int, word: String): Int {
        for (i in from..text.length - word.length) if (word.indices.all { fold(text[i + it]) == word[it] }) return i
        return -1
    }
    private fun fits(text: String, from: Int, pattern: String): Boolean {
        var (t, p) = from to 0
        var (star, resume) = -1 to from
        while (t < text.length) when {
            p < pattern.length && pattern[p] != '*' && (pattern[p] == '?' || pattern[p] == fold(text[t])) -> { t++; p++ }
            p < pattern.length && pattern[p] == '*' -> { star = p++; resume = t }
            star >= 0 -> { p = star + 1; t = ++resume }
            else -> return false
        }
        return (p until pattern.length).all { pattern[it] == '*' }
    }
}
