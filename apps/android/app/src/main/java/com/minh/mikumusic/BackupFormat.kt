package com.minh.mikumusic

object BackupFormat {
    val audioExtensions = setOf("mp3", "m4a", "aac", "flac", "wav", "ogg")
    fun validId(id: String): Boolean = id.length in 1..128 && Regex("[A-Za-z0-9_-]+").matches(id)
    fun mediaFile(name: String): String {
        require(!name.contains('\\') && !name.contains(':') && !name.contains('\u0000')) { "Đường dẫn sao lưu không hợp lệ" }
        val pieces = name.split('/')
        require(pieces.size == 2 && pieces[0] == "media") { "Tệp phải nằm trong media/" }
        val filename = pieces[1]
        require(validId(filename.substringBeforeLast('.', "")) && filename.substringAfterLast('.', "") in audioExtensions) { "Tên hoặc định dạng tệp không hợp lệ" }
        return filename
    }
}
