package com.minh.mikumusic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LibraryPreferencesTest {
    @Test fun restoresUniqueStringIdsInOrder() {
        assertEquals(listOf("track-b", "track-a"), LibraryPreferences.readIds("[\"track-b\",\"track-a\",\"track-b\",42,null,\"\"]"))
    }
    @Test fun invalidPreferencesDoNotBlockLibraryStartup() {
        for (value in listOf("not json", "{}", "null", "[")) assertTrue(LibraryPreferences.readIds(value).isEmpty())
    }
}
