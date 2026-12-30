//! Packages from before those Arcnix installs, as their publisher released them. Arcnix never
//! installed them: they are for this crate's own tests, to have something to update.
use super::octoscode_records::{Component, Release};

pub static RELEASES: [Release; 4] = [
    Release {
        component: Component::Octoscode,
        version: "0.3.0",
        machine: "x86_64",
        archive: "8f20bce688063769baa523ff3a7b23d748aa8e908530e6e6378607eb34e7bb01",
        files: &[(
            "octoscode",
            "b26de9fed28657122b62843350cb0530ba4eea603ee9f5acef2678550cd0cd6c",
        )],
    },
    Release {
        component: Component::Octoscode,
        version: "0.3.0",
        machine: "aarch64",
        archive: "c411e5649c42ab349f1e1fb3b75c551078b12dcf23d7e97e61ae82515d374f9d",
        files: &[(
            "octoscode",
            "afc1fc067408274d8c11478b748de4c86a471e3efb35e0db3a9fa7d7751c3f8f",
        )],
    },
    Release {
        component: Component::Octos,
        version: "2.0.3-rc.13",
        machine: "x86_64",
        archive: "e7542a7c7391dc8a74a6c25d29dd92a8996a7189615152cd38845d917a98b449",
        files: &[
            (
                "account_manager",
                "cdbead3c85dcc390c2e76bce1da0774f43b1956f39da65bba06cc41ab0c1ca91",
            ),
            (
                "clock",
                "25f11d51eab97c06e043297653093fc593bbd9c143325bc5c2c7156eb5fc4ccf",
            ),
            (
                "deep_crawl",
                "75a81be7957f26af099264d652cbfd4db236098477ab3a34763dc89ec37f17f8",
            ),
            (
                "deep-search",
                "0be026ac9119b03bc14e0e16fadeb62cc850ad5a963204da7b2b608ca0f506a4",
            ),
            (
                "model_catalog.json",
                "65ee8b16156b33705e9937b8c9dc926e27aa247e30c7689f5ce3185313b91bf6",
            ),
            (
                "news_fetch",
                "1ea931a76105b6d5df38e8c6fd33c4426d4563c4d701b0f17e1232a270e8ac8d",
            ),
            (
                "octos",
                "061c33176d5d1c6d380dcfacf82dd66c146192a64cccaf09422dace6a38586e2",
            ),
            (
                "octos-sandbox",
                "e20d7a4a19202816d13418016a6be0e6409331ddd1d18c217459135633da823d",
            ),
            (
                "send_email",
                "b1520b6e65b99c35c10c6c4b258ac0f1414652612a7aaac4ead6cf7955982575",
            ),
            (
                "smart_home",
                "a777d095a48688b6d2d062c27dbacaac14cfdf42a9a7fe6ae98fe94ea6e38b0b",
            ),
            (
                "voice",
                "7394221bcbf2473b7a69dd9a8fa93ccf6de03fd6c09a73b104de013a954428b3",
            ),
            (
                "weather",
                "e0e72a9fbdae5022e7edf5d5f18f841cacdc486c744e61664d11f9b35ff62a07",
            ),
        ],
    },
    Release {
        component: Component::Octos,
        version: "2.0.3-rc.13",
        machine: "aarch64",
        archive: "64b991a7b22bf92752aa3d2327eca661bce3e3f343b2f02fec31ba0546e66c4d",
        files: &[
            (
                "account_manager",
                "83367ccaa2b49993b72fa0e0f3628e6b7e6c234020213543665f368d7faa1706",
            ),
            (
                "clock",
                "a87fd99b2876c380771fbf59a9a61552b6e3b73d1e63db64594714242e2ab578",
            ),
            (
                "deep_crawl",
                "b4a0af6ed022e9a4d09b42b00c447ec7d58ed39aeac074712993860ea8f5b8b3",
            ),
            (
                "deep-search",
                "1117b404f619a28baa6ebdbeeea40e999485288f145ed3efcc1ebf8ac569f883",
            ),
            (
                "model_catalog.json",
                "65ee8b16156b33705e9937b8c9dc926e27aa247e30c7689f5ce3185313b91bf6",
            ),
            (
                "news_fetch",
                "393917c5f0463b7bae8a514af9e19e8b261e1ce3985774192c95552d0606e054",
            ),
            (
                "octos",
                "5ab6fa4cb2c8e1c9983394aa889df2fb85ecb5b7961d3e701eee97d992380f6a",
            ),
            (
                "octos-sandbox",
                "df3a2e4dabcbcf1d2e272e12f2efa0caa4368554ed090850a941527f92597c2a",
            ),
            (
                "send_email",
                "c5f516552f17458e0966f71c69a8ffe9b10aa6c23328d361faa0d34cf5781b9a",
            ),
            (
                "smart_home",
                "5141a62e85b6ce7e9e85dd7c95162909ebc004d1bc88e5523bd53e2770c22871",
            ),
            (
                "voice",
                "641673fdc04c6be14485b316b6566d454dc7817c2e911d8cbd1de4b94fda5d6b",
            ),
            (
                "weather",
                "6035a7b2cc015cf9dd3a6d21f8c96d11545cd819baf52c7969c9fdf652950a71",
            ),
        ],
    },
];
