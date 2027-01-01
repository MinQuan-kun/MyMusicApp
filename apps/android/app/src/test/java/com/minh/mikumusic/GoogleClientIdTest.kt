package com.minh.mikumusic

import org.junit.Assert.*
import org.junit.Test

class GoogleClientIdTest {
    @Test fun acceptsPublicClientIdentifiersAndTrimsInput() {
        val id = "123456789-example_Ab-9.apps.googleusercontent.com"
        assertEquals(id, GoogleClientId.normalize("  $id\n"))
        assertEquals("123456789.apps.googleusercontent.com", GoogleClientId.normalize("123456789.apps.googleusercontent.com"))
    }

    @Test fun rejectsUrlsSecretsAndScriptFragments() {
        for (input in listOf("", " ", "https://accounts.google.com", "GOCSPX-client-secret", "1234-test.apps.googleusercontent.com.evil.test", "1234-test\".apps.googleusercontent.com", "1234-test apps.googleusercontent.com", "eyJhbGciOiJSUzI1NiJ9.token.signature")) {
            assertNull("Rejected: $input", GoogleClientId.normalize(input))
        }
    }
}
