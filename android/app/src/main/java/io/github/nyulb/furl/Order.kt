package io.github.nyulb.furl

/** What a list can be sorted by. */
enum class By(val words: Int) { Name(R.string.by_name), Type(R.string.by_type), Modified(R.string.by_date), Size(R.string.by_size) }

/** How a list is sorted, by the rules of the app for the PC (`archive_model.rs`): folders on top either way, and by name what is the same otherwise. */
data class Order(val by: By, val down: Boolean) {
    /** After a tap on this one: the other way round if it is so already, and the largest and latest first. */
    fun tapped(new: By) = Order(new, if (new == by) !down else new == By.Size || new == By.Modified)

    fun of(items: List<Item>): List<Item> {
        val what: Comparator<Item> = when (by) {
            By.Name -> BY_NAME
            By.Type -> compareBy { if (it.isFolder) "" else ending(it.name) }
            By.Modified -> compareBy { it.modified }
            By.Size -> compareBy { it.size }
        }
        return items.sortedWith(compareBy<Item> { !it.isFolder }.then(if (down) what.reversed() else what).then(BY_NAME))
    }
    private fun ending(name: String) = name.substringAfterLast('.', "").map(::fold).joinToString("")
}
private val BY_NAME = Comparator<Item> { a, b -> compareNames(a.name, b.name) }.thenBy { it.path }

/** Neither case nor accents matter, and numbers count as such: 2 comes before 10. As in `names.rs`. */
fun compareNames(a: String, b: String): Int {
    var (i, k) = 0 to 0
    while (i < a.length && k < b.length) {
        if (a[i] in '0'..'9' && b[k] in '0'..'9') {
            val (endA, endB) = endOfNumber(a, i) to endOfNumber(b, k)
            while (i < endA && a[i] == '0') i++
            while (k < endB && b[k] == '0') k++
            // the longer one is larger
            if (endA - i != endB - k) return (endA - i).compareTo(endB - k)
            while (i < endA) { if (a[i] != b[k]) return a[i].compareTo(b[k]); i++; k++ }
            continue
        }
        val order = fold(a[i++]).compareTo(fold(b[k++]))
        if (order != 0) return order
    }
    val rest = (a.length - i).compareTo(b.length - k)
    return if (rest != 0) rest else a.compareTo(b)
}
private fun endOfNumber(s: String, from: Int): Int { var i = from; while (i < s.length && s[i] in '0'..'9') i++; return i }
