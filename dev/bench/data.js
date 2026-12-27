window.BENCHMARK_DATA = {
  "lastUpdate": 1798404931884,
  "repoUrl": "https://github.com/dprint/jsonc-parser",
  "entries": {
    "Benchmark": [
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "f79d24cc3ef3c1ce2517c4db7ff654b9a7cc02fb",
          "message": "chore: Fix benchmark deploy step.",
          "timestamp": "2021-04-02T16:40:29-04:00",
          "tree_id": "d10dced634b4e4e6768ce11ca4f205086354b4fd",
          "url": "https://github.com/dprint/jsonc-parser/commit/f79d24cc3ef3c1ce2517c4db7ff654b9a7cc02fb"
        },
        "date": 1617396172463,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 140988567,
            "range": "± 5677583",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 165642972,
            "range": "± 3980526",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 172275,
            "range": "± 33391",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 214306,
            "range": "± 54631",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 50563,
            "range": "± 10570",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 50986,
            "range": "± 5492",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "07bbde4620374dd37ddc8334162d833ca98e2e80",
          "message": "chore(scanner): Use a char iterator instead of allocating a vector of chars.",
          "timestamp": "2021-04-02T17:47:05-04:00",
          "tree_id": "539c25ee9488fbc87ef0978e81ac1fa4c60ad39d",
          "url": "https://github.com/dprint/jsonc-parser/commit/07bbde4620374dd37ddc8334162d833ca98e2e80"
        },
        "date": 1617400161835,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 134697670,
            "range": "± 7009667",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 160727909,
            "range": "± 7575121",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 212512,
            "range": "± 9091",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 255581,
            "range": "± 8492",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 70738,
            "range": "± 1414",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 71150,
            "range": "± 3672",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "84f3b537355e866dc5389d822ed10c95c9df6b5f",
          "message": "perf: Comment text references original string (part of #10)",
          "timestamp": "2021-04-02T18:06:06-04:00",
          "tree_id": "1663de640af21a1a315843595158fd19dd31b57d",
          "url": "https://github.com/dprint/jsonc-parser/commit/84f3b537355e866dc5389d822ed10c95c9df6b5f"
        },
        "date": 1617401316667,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 123925235,
            "range": "± 8943739",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 154665110,
            "range": "± 17871619",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 178589,
            "range": "± 19557",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 216027,
            "range": "± 20409",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 43346,
            "range": "± 5490",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 42185,
            "range": "± 6088",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "620807aa79d639cd69d6147afa2ab4a474c439a4",
          "message": "perf: Reference original string for word and number literals (More work for #10)",
          "timestamp": "2021-04-02T18:45:06-04:00",
          "tree_id": "d909147c722d2e11006507d403e96eec16d16821",
          "url": "https://github.com/dprint/jsonc-parser/commit/620807aa79d639cd69d6147afa2ab4a474c439a4"
        },
        "date": 1617403665573,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 140116759,
            "range": "± 18228302",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 162037660,
            "range": "± 12535190",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 204224,
            "range": "± 39735",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 242315,
            "range": "± 40806",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 48086,
            "range": "± 7287",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 50842,
            "range": "± 7743",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "c2777030c13adf4162fefed691d8fefe127d8266",
          "message": "perf: #10 - Reference the original string for string literals more often.",
          "timestamp": "2021-04-02T19:26:21-04:00",
          "tree_id": "6cfb8f70bd28056c715fef8fdaa959786fd7f155",
          "url": "https://github.com/dprint/jsonc-parser/commit/c2777030c13adf4162fefed691d8fefe127d8266"
        },
        "date": 1617406128515,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 124763267,
            "range": "± 6681993",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 161634298,
            "range": "± 13965490",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 135194,
            "range": "± 15942",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 183321,
            "range": "± 30977",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 49489,
            "range": "± 6299",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 50987,
            "range": "± 5197",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "0afe9434e7e5e99fed768761a5e9be7882c91a80",
          "message": "chore(release): 0.16.0",
          "timestamp": "2021-04-02T20:14:46-04:00",
          "tree_id": "9d51a07b06c77b8fc5d1050d193edeb1ad847745",
          "url": "https://github.com/dprint/jsonc-parser/commit/0afe9434e7e5e99fed768761a5e9be7882c91a80"
        },
        "date": 1617408984195,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 88782896,
            "range": "± 329714",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 108709343,
            "range": "± 1196432",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 91363,
            "range": "± 896",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 132250,
            "range": "± 1590",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 35477,
            "range": "± 180",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 36191,
            "range": "± 168",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "a2b22834c658ba610cd40ed53e323acf0f8b83fd",
          "message": "feat: #5 - Add `parse_to_serde_value` under \"serde\" feature.",
          "timestamp": "2021-04-03T11:36:58-04:00",
          "tree_id": "732414acf1164cac417a57ce7972507a9a986700",
          "url": "https://github.com/dprint/jsonc-parser/commit/a2b22834c658ba610cd40ed53e323acf0f8b83fd"
        },
        "date": 1617464345445,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 118338273,
            "range": "± 600406",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 141815266,
            "range": "± 1515681",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 125401,
            "range": "± 545",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 180582,
            "range": "± 1310",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 49727,
            "range": "± 247",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 50573,
            "range": "± 150",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "c87687bd6fb2152dd95968d9bd874a9f22235d4d",
          "message": "chore(release): 0.17.0",
          "timestamp": "2021-04-03T11:43:21-04:00",
          "tree_id": "4469f77453192e25b27b63d1361ef38f025d5c13",
          "url": "https://github.com/dprint/jsonc-parser/commit/c87687bd6fb2152dd95968d9bd874a9f22235d4d"
        },
        "date": 1617464733965,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 110132448,
            "range": "± 10213448",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 124952666,
            "range": "± 19342274",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 111009,
            "range": "± 17309",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 149365,
            "range": "± 22465",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 48219,
            "range": "± 4161",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 50594,
            "range": "± 1689",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "iwanabethatguy@qq.com",
            "name": "IWANABETHATGUY",
            "username": "IWANABETHATGUY"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "5e54cddfcb61816c021342bbc85e2d57f26e3111",
          "message": "Add link to benchmarks in contributing.md",
          "timestamp": "2021-04-07T17:15:24-04:00",
          "tree_id": "fa22a3c2a8c9705f8114e9de87fb5546553bc3bb",
          "url": "https://github.com/dprint/jsonc-parser/commit/5e54cddfcb61816c021342bbc85e2d57f26e3111"
        },
        "date": 1617830261298,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 114844108,
            "range": "± 3291203",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 144583927,
            "range": "± 5630215",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 126652,
            "range": "± 13433",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 177902,
            "range": "± 17429",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 47254,
            "range": "± 5884",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 48435,
            "range": "± 5976",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "6ef505db6dd0331ab85bb386acfbcdda6a713f42",
          "message": "chore: Upgrade dprint and format code.",
          "timestamp": "2021-04-07T17:19:30-04:00",
          "tree_id": "04358839e8d9bd4511cf0a0a6b035aa9e2de516c",
          "url": "https://github.com/dprint/jsonc-parser/commit/6ef505db6dd0331ab85bb386acfbcdda6a713f42"
        },
        "date": 1617830508800,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 107081402,
            "range": "± 6231692",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 129446922,
            "range": "± 8854199",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 116440,
            "range": "± 17785",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 163892,
            "range": "± 22768",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 46344,
            "range": "± 6517",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 44845,
            "range": "± 7804",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "ed1a18d05887e2e8ebf57b8a7692022566e9da1c",
          "message": "chore: Fix clippy errors.",
          "timestamp": "2021-05-09T13:43:43-04:00",
          "tree_id": "74f783ba372401c2ec474b0cc3c621114f870f1e",
          "url": "https://github.com/dprint/jsonc-parser/commit/ed1a18d05887e2e8ebf57b8a7692022566e9da1c"
        },
        "date": 1620582401557,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 125348873,
            "range": "± 4020906",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 147543416,
            "range": "± 13348587",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 128159,
            "range": "± 14535",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 177971,
            "range": "± 20253",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 45880,
            "range": "± 4172",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 44283,
            "range": "± 7115",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "1a179350f0dad472b36adfbd57798b32ccaabeda",
          "message": "chore: Add serde to benchmark.",
          "timestamp": "2021-05-09T13:45:14-04:00",
          "tree_id": "d4fe24f8f78e9584b1240c383a22a377ba8043ce",
          "url": "https://github.com/dprint/jsonc-parser/commit/1a179350f0dad472b36adfbd57798b32ccaabeda"
        },
        "date": 1620582475960,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 112280047,
            "range": "± 6792026",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 47366479,
            "range": "± 3502937",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 127187646,
            "range": "± 9941204",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 120788,
            "range": "± 14607",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 171557,
            "range": "± 30583",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 39077,
            "range": "± 4527",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 41683,
            "range": "± 5467",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "1fa67f13dac0107ede63f650752d8b6a60525149",
          "message": "docs: document using \"serde\" feature for `parse_to_serde_value`\n\nCloses #20",
          "timestamp": "2021-12-11T12:17:37-05:00",
          "tree_id": "ff3a54088fbb6d3515bfa040f162ff276700bba8",
          "url": "https://github.com/dprint/jsonc-parser/commit/1fa67f13dac0107ede63f650752d8b6a60525149"
        },
        "date": 1639243212520,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 97838298,
            "range": "± 720470",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 42545833,
            "range": "± 1621400",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 113725566,
            "range": "± 2616545",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 96493,
            "range": "± 211",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 139618,
            "range": "± 463",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 35958,
            "range": "± 111",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 36666,
            "range": "± 89",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "3e52cb4acfc1b93d3b3349b2b465c3b82e384bb7",
          "message": "Format.",
          "timestamp": "2021-12-11T12:26:43-05:00",
          "tree_id": "334929894423ce21a578fe39488ef1b85a1ae9ef",
          "url": "https://github.com/dprint/jsonc-parser/commit/3e52cb4acfc1b93d3b3349b2b465c3b82e384bb7"
        },
        "date": 1639243751338,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 117140013,
            "range": "± 12311459",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 41415834,
            "range": "± 9166990",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 146429407,
            "range": "± 16816536",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 119684,
            "range": "± 14347",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 168679,
            "range": "± 21137",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 46357,
            "range": "± 6824",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 46406,
            "range": "± 7023",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "1de642cbc48e22845b7e01fee6a2e139af9d1ba3",
          "message": "chore: format - use indent width of 2",
          "timestamp": "2021-12-11T12:35:04-05:00",
          "tree_id": "fb964bd8ff29d0c71ca57cd22b5f4924ab775d0c",
          "url": "https://github.com/dprint/jsonc-parser/commit/1de642cbc48e22845b7e01fee6a2e139af9d1ba3"
        },
        "date": 1639244254776,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 121401815,
            "range": "± 7271843",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 46095649,
            "range": "± 6505163",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 143431280,
            "range": "± 12551876",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 119810,
            "range": "± 14691",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 167788,
            "range": "± 15859",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 45192,
            "range": "± 11225",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 46371,
            "range": "± 8173",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "515b6f18920f498870d36f274dcf0121e178ae0b",
          "message": "chore: fix unicode test",
          "timestamp": "2021-12-11T12:38:53-05:00",
          "tree_id": "d6421064ebc1e8ab695399265dc121f664aeaca6",
          "url": "https://github.com/dprint/jsonc-parser/commit/515b6f18920f498870d36f274dcf0121e178ae0b"
        },
        "date": 1639244483001,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 114997615,
            "range": "± 8939459",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 53865015,
            "range": "± 3693593",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 135840802,
            "range": "± 8853060",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 116149,
            "range": "± 22753",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 168640,
            "range": "± 54778",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 43162,
            "range": "± 7860",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 44170,
            "range": "± 8825",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "ca3476358b743c0f92c9d9d129fb2b1aea3e647b",
          "message": "fix: correct end position of error range when at multi-byte character",
          "timestamp": "2021-12-11T13:09:29-05:00",
          "tree_id": "293c810977979d575ee1a6d756643f24aca6f9c1",
          "url": "https://github.com/dprint/jsonc-parser/commit/ca3476358b743c0f92c9d9d129fb2b1aea3e647b"
        },
        "date": 1639248363855,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 119002960,
            "range": "± 799522",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 51155277,
            "range": "± 1704271",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 137521629,
            "range": "± 1092916",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 120243,
            "range": "± 979",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 174437,
            "range": "± 964",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 44580,
            "range": "± 184",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 45458,
            "range": "± 260",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "b1977115bf8ff12c50eee5b1343979f53885b241",
          "message": "chore: fix CI",
          "timestamp": "2021-12-11T13:47:43-05:00",
          "tree_id": "222aad3abca982e9ad5304fb65ee0dd155dd8351",
          "url": "https://github.com/dprint/jsonc-parser/commit/b1977115bf8ff12c50eee5b1343979f53885b241"
        },
        "date": 1639248581054,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 97291534,
            "range": "± 406222",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 42270730,
            "range": "± 1810612",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 112565842,
            "range": "± 1386770",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 96056,
            "range": "± 168",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 138850,
            "range": "± 317",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 35697,
            "range": "± 261",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 36370,
            "range": "± 67",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "65cccfcec4685c26c39fd1a45a6ed8c0596b5257",
          "message": "refactor: store ranges as a start and end position (#22)",
          "timestamp": "2022-01-16T18:29:36-05:00",
          "tree_id": "5fa6168fa0434c292061633aa25137c80d69ac42",
          "url": "https://github.com/dprint/jsonc-parser/commit/65cccfcec4685c26c39fd1a45a6ed8c0596b5257"
        },
        "date": 1642375952572,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 117773096,
            "range": "± 19542289",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 38256708,
            "range": "± 7884190",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 137606473,
            "range": "± 18498329",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 116735,
            "range": "± 26766",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 169905,
            "range": "± 41972",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 38886,
            "range": "± 9324",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 41426,
            "range": "± 7512",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e2c0e2292325fe56cbbd381992079994abb4d859",
          "message": "refactor: remove line numbers from `Range` (#24)",
          "timestamp": "2022-01-29T18:12:12-05:00",
          "tree_id": "735b409c2288ee6805bfeb9d23f88150fb627043",
          "url": "https://github.com/dprint/jsonc-parser/commit/e2c0e2292325fe56cbbd381992079994abb4d859"
        },
        "date": 1643498080516,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 93005067,
            "range": "± 10833884",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 45646235,
            "range": "± 7623538",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 131160139,
            "range": "± 18823083",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 113211,
            "range": "± 28335",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 156301,
            "range": "± 20378",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 36512,
            "range": "± 5565",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 37610,
            "range": "± 7487",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "c67569a2dc9dc6f061a29ea32ca5ccb165aa4ea9",
          "message": "chore(release): 0.19.0",
          "timestamp": "2022-01-29T18:13:52-05:00",
          "tree_id": "deaba08cff40c94513252c6c132b59cf206d359b",
          "url": "https://github.com/dprint/jsonc-parser/commit/c67569a2dc9dc6f061a29ea32ca5ccb165aa4ea9"
        },
        "date": 1643498174119,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 99284160,
            "range": "± 1281981",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 46608168,
            "range": "± 2729101",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 137491375,
            "range": "± 3397090",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 126991,
            "range": "± 550",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 179275,
            "range": "± 3809",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 40773,
            "range": "± 1489",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 41624,
            "range": "± 1984",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "572c86a55287525959e6729aaa98c0d17528a558",
          "message": "feat: ability to parse strictly as JSON (#25)",
          "timestamp": "2022-07-26T20:42:00-04:00",
          "tree_id": "cf9b93346b522437b3987cc44ed6a4436fb822d7",
          "url": "https://github.com/dprint/jsonc-parser/commit/572c86a55287525959e6729aaa98c0d17528a558"
        },
        "date": 1658882647874,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 76485517,
            "range": "± 1054268",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 44248587,
            "range": "± 4427561",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 113290387,
            "range": "± 3894298",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 99426,
            "range": "± 201",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 148435,
            "range": "± 827",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 41482,
            "range": "± 156",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 42287,
            "range": "± 109",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "bfee0d972fb3a002568f60de8b224ce72ebef2fb",
          "message": "0.20.0",
          "timestamp": "2022-07-26T20:42:45-04:00",
          "tree_id": "ccb7de14ff9eb3a9910f07182ee21c1b7cda13e3",
          "url": "https://github.com/dprint/jsonc-parser/commit/bfee0d972fb3a002568f60de8b224ce72ebef2fb"
        },
        "date": 1658882714864,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 75334603,
            "range": "± 1489866",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 43475152,
            "range": "± 3896572",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 111200857,
            "range": "± 3196042",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 95305,
            "range": "± 152",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 141818,
            "range": "± 1380",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 36036,
            "range": "± 119",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 37089,
            "range": "± 258",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "me@kitsonkelly.com",
            "name": "Kitson Kelly",
            "username": "kitsonk"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e6525febaa079bc47619fd8d94664f2921aa95d3",
          "message": "feat: add from trait for serde value (#30)\n\nCloses: #26",
          "timestamp": "2022-08-04T22:48:37-04:00",
          "tree_id": "e83043fca6691d4555a2b5cfd541c49b7ea8416a",
          "url": "https://github.com/dprint/jsonc-parser/commit/e6525febaa079bc47619fd8d94664f2921aa95d3"
        },
        "date": 1659667853981,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 75888939,
            "range": "± 1762170",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 39424292,
            "range": "± 523120",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 110079252,
            "range": "± 5572269",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 99905,
            "range": "± 1188",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 145550,
            "range": "± 757",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 32262,
            "range": "± 429",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 32990,
            "range": "± 502",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "085f0be153c608f826de9988f29c10573b3bc05f",
          "message": "0.21.0",
          "timestamp": "2022-08-04T22:49:57-04:00",
          "tree_id": "f6119dda768ded197ababcaf7b74ffa480ce1bbb",
          "url": "https://github.com/dprint/jsonc-parser/commit/085f0be153c608f826de9988f29c10573b3bc05f"
        },
        "date": 1659667950183,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 78106255,
            "range": "± 8103377",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 42131405,
            "range": "± 7618658",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 113887610,
            "range": "± 13814838",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 98096,
            "range": "± 25716",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 148693,
            "range": "± 24663",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 33849,
            "range": "± 8382",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 36052,
            "range": "± 8277",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "f2cee75bb8d3878cf99a479c21d7d1769fb6ccac",
          "message": "fix: support parsing exponent without plus or minus sign (#32)",
          "timestamp": "2023-04-28T10:50:02-04:00",
          "tree_id": "47edceacea14c0b735524beedc826a482dc74a60",
          "url": "https://github.com/dprint/jsonc-parser/commit/f2cee75bb8d3878cf99a479c21d7d1769fb6ccac"
        },
        "date": 1682693506007,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 61804242,
            "range": "± 1658803",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 34351456,
            "range": "± 1946537",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 94128610,
            "range": "± 3308684",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 85323,
            "range": "± 185",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 132853,
            "range": "± 281",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 36025,
            "range": "± 70",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 36854,
            "range": "± 79",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "dsherret@gmail.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "distinct": true,
          "id": "10793bc2cd72b4296d3ce6384edb828f149be2b5",
          "message": "ci: add release workflow",
          "timestamp": "2023-04-28T10:52:17-04:00",
          "tree_id": "ee6ea3c8f19a30cb675d9fa82564fb7324ae5c72",
          "url": "https://github.com/dprint/jsonc-parser/commit/10793bc2cd72b4296d3ce6384edb828f149be2b5"
        },
        "date": 1682693691025,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 79989986,
            "range": "± 4076456",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 48557103,
            "range": "± 2070115",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 124182328,
            "range": "± 4341197",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 100463,
            "range": "± 5550",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 156448,
            "range": "± 10575",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 40385,
            "range": "± 2141",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 41129,
            "range": "± 2274",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "029a1fe226c07376dc3913ce10d3dbd823c23e18",
          "message": "0.21.1",
          "timestamp": "2023-04-28T14:57:49Z",
          "tree_id": "730aa1d766918b23d5b104904736137cb79e7427",
          "url": "https://github.com/dprint/jsonc-parser/commit/029a1fe226c07376dc3913ce10d3dbd823c23e18"
        },
        "date": 1682693984860,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 65586059,
            "range": "± 773606",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 41979221,
            "range": "± 994541",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 102210682,
            "range": "± 4280378",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 86993,
            "range": "± 212",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 133674,
            "range": "± 428",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 36015,
            "range": "± 87",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 36801,
            "range": "± 73",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "7397ef38e4dca7ff18897e5a103d14164be84d69",
          "message": "chore: upgrade ci caching (#34)",
          "timestamp": "2023-07-18T11:23:05-04:00",
          "tree_id": "496d05b239e138298e7d154b5a72b55451b26ddb",
          "url": "https://github.com/dprint/jsonc-parser/commit/7397ef38e4dca7ff18897e5a103d14164be84d69"
        },
        "date": 1689693897855,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 65843455,
            "range": "± 812752",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 44745576,
            "range": "± 2947620",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 103985438,
            "range": "± 4281914",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 87035,
            "range": "± 203",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 134494,
            "range": "± 347",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 38925,
            "range": "± 240",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 39846,
            "range": "± 267",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e8ccdcf739526ae6d008a3cffa0f5ae8f3ac231f",
          "message": "feat: `Node` - add `as_x` helper properties (#35)",
          "timestamp": "2023-07-27T18:52:16-04:00",
          "tree_id": "1b0c97457b7bd86d8276b27836ceb66233ad0fb4",
          "url": "https://github.com/dprint/jsonc-parser/commit/e8ccdcf739526ae6d008a3cffa0f5ae8f3ac231f"
        },
        "date": 1690498445054,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 57014214,
            "range": "± 7416427",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 31456583,
            "range": "± 6043704",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 89548268,
            "range": "± 11783131",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 75432,
            "range": "± 12940",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 115493,
            "range": "± 25305",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 32067,
            "range": "± 3594",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 33237,
            "range": "± 5858",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "47e81eccefd32ad829db05487947adbab881e189",
          "message": "0.22.0",
          "timestamp": "2023-07-27T22:53:07Z",
          "tree_id": "36346788bbc0feb85493dc52fa743f527f3f986a",
          "url": "https://github.com/dprint/jsonc-parser/commit/47e81eccefd32ad829db05487947adbab881e189"
        },
        "date": 1690498494134,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 59887461,
            "range": "± 2350430",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29776257,
            "range": "± 3960175",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 90711338,
            "range": "± 6672625",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 85045,
            "range": "± 1286",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 139010,
            "range": "± 1209",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 34469,
            "range": "± 347",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 35246,
            "range": "± 643",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "abd65a888339815d3a8c80359ddc918c2b4c25c2",
          "message": "0.22.1",
          "timestamp": "2023-07-27T23:08:37Z",
          "tree_id": "115e0963c02bde2587cfba66b918248d36397646",
          "url": "https://github.com/dprint/jsonc-parser/commit/abd65a888339815d3a8c80359ddc918c2b4c25c2"
        },
        "date": 1690499414591,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 59691726,
            "range": "± 1603273",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 30615159,
            "range": "± 3426332",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 91599489,
            "range": "± 3087044",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 83478,
            "range": "± 547",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 132695,
            "range": "± 736",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 33442,
            "range": "± 633",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 34464,
            "range": "± 486",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "02dcfd148a00c1ca84b575f907ae40e2ab277f03",
          "message": "fix: correct lifetimes on helper return values (#36)",
          "timestamp": "2023-07-27T19:07:58-04:00",
          "tree_id": "2eab49614b8c4186721b6736f636d3dd983c7430",
          "url": "https://github.com/dprint/jsonc-parser/commit/02dcfd148a00c1ca84b575f907ae40e2ab277f03"
        },
        "date": 1690499421550,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 83231926,
            "range": "± 7526417",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 53731027,
            "range": "± 5240190",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 130506219,
            "range": "± 12079193",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 101953,
            "range": "± 12577",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 154940,
            "range": "± 19971",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 40729,
            "range": "± 9160",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 41830,
            "range": "± 6463",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c4eaf5bcea675dd3ed9f0f2145326bb31744f6bb",
          "message": "feat: helper methods on Value (#37)",
          "timestamp": "2023-10-27T01:19:23-04:00",
          "tree_id": "aee5d2df8ab41404b8a9ae3a9f0e661bdf6634cc",
          "url": "https://github.com/dprint/jsonc-parser/commit/c4eaf5bcea675dd3ed9f0f2145326bb31744f6bb"
        },
        "date": 1698384079822,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 86609963,
            "range": "± 477229",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 31694514,
            "range": "± 2562472",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 118087739,
            "range": "± 3497509",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 111356,
            "range": "± 1764",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 155822,
            "range": "± 1003",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 36133,
            "range": "± 712",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 37109,
            "range": "± 545",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2c70e2aaffc4ec29f979120ac3fa3d9f6e1d34c5",
          "message": "feat: add preserve_order feature (#39)",
          "timestamp": "2023-10-27T01:21:09-04:00",
          "tree_id": "24b8ae1f678199a220ae699cacd95c4ece8b8d9d",
          "url": "https://github.com/dprint/jsonc-parser/commit/2c70e2aaffc4ec29f979120ac3fa3d9f6e1d34c5"
        },
        "date": 1698384182026,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 80783441,
            "range": "± 1193132",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 46032092,
            "range": "± 2565685",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 113197127,
            "range": "± 2015912",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 101955,
            "range": "± 178",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 130192,
            "range": "± 409",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 37755,
            "range": "± 81",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 38405,
            "range": "± 94",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "a3690d0608a0805227bd393aa154e3975d7e2536",
          "message": "0.23.0",
          "timestamp": "2023-10-27T05:21:52Z",
          "tree_id": "85bf4b430822ffd64c1a8fe778eb5775d1886e62",
          "url": "https://github.com/dprint/jsonc-parser/commit/a3690d0608a0805227bd393aa154e3975d7e2536"
        },
        "date": 1698384238300,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 93279521,
            "range": "± 2790220",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 43676719,
            "range": "± 1656392",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 128732625,
            "range": "± 4560152",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 117476,
            "range": "± 17248",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 168828,
            "range": "± 25218",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 43183,
            "range": "± 6181",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 45126,
            "range": "± 7938",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "3c9eab0582f90634dbcea1a3cfc8c46381456d45",
          "message": "feat: CST and first class manipulation API (#41)",
          "timestamp": "2024-10-19T11:50:00-04:00",
          "tree_id": "37a18a9010d3b3526ddadc2a7e682c67742e6106",
          "url": "https://github.com/dprint/jsonc-parser/commit/3c9eab0582f90634dbcea1a3cfc8c46381456d45"
        },
        "date": 1729353076224,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44085270.1,
            "range": "± 1426970.88",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27517360.2,
            "range": "± 1782209.86",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 66689690.1,
            "range": "± 3132768.44",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 64476.49,
            "range": "± 1625.39",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83835.24,
            "range": "± 754.49",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 23328.59,
            "range": "± 212.23",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 23791.61,
            "range": "± 159.10",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "438b362104c8852085a912d5fa31800b0dc93aff",
          "message": "feat: improve error struct (#42)",
          "timestamp": "2024-10-19T13:21:30-04:00",
          "tree_id": "4870949e41b6fc9a93c90201c76fe244dbe5de68",
          "url": "https://github.com/dprint/jsonc-parser/commit/438b362104c8852085a912d5fa31800b0dc93aff"
        },
        "date": 1729358567950,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44137449.2,
            "range": "± 539291.06",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 25934291.7,
            "range": "± 788987.77",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 64696972.3,
            "range": "± 1072695.12",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 62883.13,
            "range": "± 509.49",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83177.23,
            "range": "± 1477.04",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22386.81,
            "range": "± 257.55",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22881.82,
            "range": "± 476.44",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "8bafd2d4f571c9f1f89a801be863ab78112ccb09",
          "message": "chore: update release script version (#43)",
          "timestamp": "2024-10-19T13:26:33-04:00",
          "tree_id": "0e6f78ebf45b5393997c813fba263aaac50bbd24",
          "url": "https://github.com/dprint/jsonc-parser/commit/8bafd2d4f571c9f1f89a801be863ab78112ccb09"
        },
        "date": 1729358873767,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 46489331.3,
            "range": "± 894378.40",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29163009.8,
            "range": "± 2372391.29",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 69601643.6,
            "range": "± 1697083.03",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 62780.22,
            "range": "± 689.59",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82517.58,
            "range": "± 1811.06",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22351.95,
            "range": "± 313.21",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22798.61,
            "range": "± 180.76",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "cd7948863dec71d543c23701582b38446ae1477c",
          "message": "0.24.0",
          "timestamp": "2024-10-19T17:27:04Z",
          "tree_id": "95dacedaaec064998fe59ff2dfacaa46dd19a84c",
          "url": "https://github.com/dprint/jsonc-parser/commit/cd7948863dec71d543c23701582b38446ae1477c"
        },
        "date": 1729358902890,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44634266.3,
            "range": "± 1994321.46",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 26858737.6,
            "range": "± 1428849.35",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 70585012,
            "range": "± 3837595.99",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63081.78,
            "range": "± 804.76",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82954.37,
            "range": "± 1181.27",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22289.45,
            "range": "± 1513.81",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22845.6,
            "range": "± 175.34",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d70dd48da96aacedc230c4fa91adc23dc7e78dbf",
          "message": "feat: improve cst manipulation implementation (#44)",
          "timestamp": "2024-10-19T18:01:53-04:00",
          "tree_id": "201336b80e7c5dabea2d65d9bd52fdba9c76dcec",
          "url": "https://github.com/dprint/jsonc-parser/commit/d70dd48da96aacedc230c4fa91adc23dc7e78dbf"
        },
        "date": 1729375394100,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 48330136,
            "range": "± 406219.97",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 30349279.8,
            "range": "± 1964762.73",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 70916586.8,
            "range": "± 1751065.23",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63391.77,
            "range": "± 913.85",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82791.22,
            "range": "± 621.60",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22374.61,
            "range": "± 295.04",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22872.78,
            "range": "± 253.92",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "bd193327e2afef28f339148c6d18ef18a80e7089",
          "message": "0.25.0",
          "timestamp": "2024-10-19T22:02:30Z",
          "tree_id": "a7d25edf429a8b1d4fd0f2369ecee685eb11f1a6",
          "url": "https://github.com/dprint/jsonc-parser/commit/bd193327e2afef28f339148c6d18ef18a80e7089"
        },
        "date": 1729375429294,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45679128.1,
            "range": "± 1075297.41",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27396562.8,
            "range": "± 1787129.19",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 66734716.7,
            "range": "± 2557206.27",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63945.98,
            "range": "± 716.35",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83213.31,
            "range": "± 1842.94",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22513.61,
            "range": "± 324.02",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 23050.51,
            "range": "± 1168.74",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "8ab43d24340c30926502c0134628cb8024ca73d8",
          "message": "feat(cst): add `_or_set` methods (#45)",
          "timestamp": "2024-10-20T00:35:46-04:00",
          "tree_id": "11f46d48babbf606ecb8554af0a5e5a9bb4cc226",
          "url": "https://github.com/dprint/jsonc-parser/commit/8ab43d24340c30926502c0134628cb8024ca73d8"
        },
        "date": 1729399025832,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 46691448.3,
            "range": "± 504366.95",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 30464398.8,
            "range": "± 3643073.79",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 70826502.3,
            "range": "± 2742860.48",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 62961.53,
            "range": "± 898.91",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83049.6,
            "range": "± 821.40",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22347.88,
            "range": "± 271.84",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22887.57,
            "range": "± 198.04",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "c08992d3adc1a72d9354c209fd3cf3ca70061b24",
          "message": "0.25.1",
          "timestamp": "2024-10-20T04:36:19Z",
          "tree_id": "f289ce7c9b98e8f9505703583881bc12c6f72e8b",
          "url": "https://github.com/dprint/jsonc-parser/commit/c08992d3adc1a72d9354c209fd3cf3ca70061b24"
        },
        "date": 1729399056739,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44952256.2,
            "range": "± 1287259.71",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 26902921.7,
            "range": "± 2263749.03",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 66587792.1,
            "range": "± 2054455.28",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63381.86,
            "range": "± 469.23",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82572.59,
            "range": "± 1523.32",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22304.13,
            "range": "± 192.28",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22878.65,
            "range": "± 283.20",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "ea87b57fb5b312e80ea1a9bbc6a545fa9ea6f0c4",
          "message": "feat(cst): CstObject.ensure_multiline() (#46)",
          "timestamp": "2024-10-21T11:00:29-04:00",
          "tree_id": "be4cc36fac6a2bf6675e21e6b6e32d098badd699",
          "url": "https://github.com/dprint/jsonc-parser/commit/ea87b57fb5b312e80ea1a9bbc6a545fa9ea6f0c4"
        },
        "date": 1729522931113,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 46415597.9,
            "range": "± 967936.57",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28770825.7,
            "range": "± 2456268.29",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 69610122.6,
            "range": "± 1836632.98",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63330.61,
            "range": "± 925.68",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82883.46,
            "range": "± 853.16",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22302.87,
            "range": "± 232.93",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22903.47,
            "range": "± 300.02",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "800c08763866518c376cffb6516c6e15a27dbe9c",
          "message": "0.25.2",
          "timestamp": "2024-10-21T15:01:17Z",
          "tree_id": "beef9dec8e7f95466c9cbdf6e9993564dfc991ce",
          "url": "https://github.com/dprint/jsonc-parser/commit/800c08763866518c376cffb6516c6e15a27dbe9c"
        },
        "date": 1729522958993,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45116640.2,
            "range": "± 764496.18",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 26580944.4,
            "range": "± 2303272.33",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 65900702.5,
            "range": "± 2014156.39",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63755.54,
            "range": "± 678.22",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83001.55,
            "range": "± 831.64",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22367.98,
            "range": "± 307.06",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22911.02,
            "range": "± 342.24",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c0d54c8bec00b09564236530866708535053e1df",
          "message": "feat(cst): insert into object or array returning get node (#47)",
          "timestamp": "2024-10-21T12:01:01-04:00",
          "tree_id": "c3bd449953c42532e6965c355ba44fc2d46884d3",
          "url": "https://github.com/dprint/jsonc-parser/commit/c0d54c8bec00b09564236530866708535053e1df"
        },
        "date": 1729526544925,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 47056387.9,
            "range": "± 1486166.09",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 31751972.6,
            "range": "± 1321350.39",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 70429307.9,
            "range": "± 1381141.48",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63248.19,
            "range": "± 291.49",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82817.46,
            "range": "± 1117.60",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22325.01,
            "range": "± 138.96",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22860.54,
            "range": "± 395.06",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "b42054f86141958db306f5f4239af1912e0d01c3",
          "message": "0.26.0",
          "timestamp": "2024-10-21T16:01:38Z",
          "tree_id": "45ce2cc6433f7ddab0c6c6df7eb8442e88976716",
          "url": "https://github.com/dprint/jsonc-parser/commit/b42054f86141958db306f5f4239af1912e0d01c3"
        },
        "date": 1729526579353,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45514106.8,
            "range": "± 1323271.41",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27160747.1,
            "range": "± 1436990.43",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 67011432.2,
            "range": "± 1820141.71",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 62779.37,
            "range": "± 730.08",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82969.34,
            "range": "± 1082.33",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22308.95,
            "range": "± 228.83",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22847.14,
            "range": "± 164.02",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "4cdfcf6e9ec3b55a6b09ee9298c45b612a3b55b1",
          "message": "fix(cst): improve insert for single line json object (#48)",
          "timestamp": "2024-10-21T13:06:49-04:00",
          "tree_id": "14ca06c0eff9dd74d970a23cb9f9b4767236e2df",
          "url": "https://github.com/dprint/jsonc-parser/commit/4cdfcf6e9ec3b55a6b09ee9298c45b612a3b55b1"
        },
        "date": 1729530490579,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 46639458.1,
            "range": "± 1156654.23",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28771286.1,
            "range": "± 2486649.35",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 70131368.6,
            "range": "± 2717228.52",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 62810.88,
            "range": "± 770.42",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82653.69,
            "range": "± 1317.31",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22329.67,
            "range": "± 335.14",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 24034.11,
            "range": "± 290.62",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "937fb2cd87c332c73619883bd8fe445635d09868",
          "message": "0.26.1",
          "timestamp": "2024-10-21T17:07:23Z",
          "tree_id": "c395558ced9fd803e9e0f9c50954c65145b05b4d",
          "url": "https://github.com/dprint/jsonc-parser/commit/937fb2cd87c332c73619883bd8fe445635d09868"
        },
        "date": 1729530522328,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44457335.4,
            "range": "± 1415457.33",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27302690.8,
            "range": "± 3044632.27",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 66864208.3,
            "range": "± 2484860.29",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 62983.93,
            "range": "± 938.87",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82211.21,
            "range": "± 717.09",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22322.45,
            "range": "± 98.79",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22772.19,
            "range": "± 251.90",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "ecb1496d0305d7864581fc16274533e5f4579b07",
          "message": "fix: do not panic parsing \\r\\n newlines (#49)",
          "timestamp": "2024-10-25T12:38:09-04:00",
          "tree_id": "31526cd2fb98c3d00bc96eb3f24d46c3a8c69a32",
          "url": "https://github.com/dprint/jsonc-parser/commit/ecb1496d0305d7864581fc16274533e5f4579b07"
        },
        "date": 1729874369118,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45952719.5,
            "range": "± 2093760.76",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 25259501.4,
            "range": "± 2007707.34",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 66070221.4,
            "range": "± 3556873.37",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63704.65,
            "range": "± 442.52",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83031.98,
            "range": "± 1245.23",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22354.53,
            "range": "± 222.97",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22775.74,
            "range": "± 177.84",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "7e148265202b712219d020ed2dbd3574e11022d2",
          "message": "0.26.2",
          "timestamp": "2024-10-25T16:38:43Z",
          "tree_id": "9c6f334d8e8fe266e94e3d189bad856711358d8f",
          "url": "https://github.com/dprint/jsonc-parser/commit/7e148265202b712219d020ed2dbd3574e11022d2"
        },
        "date": 1729874410033,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45576557.5,
            "range": "± 1153545.16",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 26778590.9,
            "range": "± 2619707.09",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 67105253.8,
            "range": "± 3059945.94",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 64868.24,
            "range": "± 1405.97",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 84173.04,
            "range": "± 704.75",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22457.05,
            "range": "± 294.80",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22931.67,
            "range": "± 177.29",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "5572e9e0ee2cbb96356a9bcd6830f84f566895b5",
          "message": "fix: do not panic on conversion from ast to serde value with invalid number value (#51)",
          "timestamp": "2025-07-22T10:31:25-04:00",
          "tree_id": "94261ee1be4ee620827cf133e9725147ea56c750",
          "url": "https://github.com/dprint/jsonc-parser/commit/5572e9e0ee2cbb96356a9bcd6830f84f566895b5"
        },
        "date": 1753194764474,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45005070.2,
            "range": "± 982860.32",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27948955,
            "range": "± 2562541.21",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 67520603.6,
            "range": "± 1696606.46",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 59851,
            "range": "± 324.04",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 79892.15,
            "range": "± 751.88",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22088.21,
            "range": "± 116.98",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22636.03,
            "range": "± 143.78",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "cf46d1089aac3fe39b477e29f552fc208f0dd46a",
          "message": "0.26.3",
          "timestamp": "2025-07-22T14:32:03Z",
          "tree_id": "a2ee5335fd8aaa3d5c13c53fcc682c28527ad2d8",
          "url": "https://github.com/dprint/jsonc-parser/commit/cf46d1089aac3fe39b477e29f552fc208f0dd46a"
        },
        "date": 1753194801983,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45728371.8,
            "range": "± 943048.17",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29400318.9,
            "range": "± 2074606.87",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 69324080.8,
            "range": "± 3021793.87",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 58732.39,
            "range": "± 442.94",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 78387.7,
            "range": "± 882.63",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 21148.54,
            "range": "± 197.20",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 21704.15,
            "range": "± 282.43",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "a1e440adb758fa06b4481788265ba39dd573866d",
          "message": "chore: update to Rust 1.89 (#53)",
          "timestamp": "2025-10-11T17:28:31-04:00",
          "tree_id": "67c4de5b1dee7b88096861113c1c38415670085b",
          "url": "https://github.com/dprint/jsonc-parser/commit/a1e440adb758fa06b4481788265ba39dd573866d"
        },
        "date": 1760218189349,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44797363,
            "range": "± 1627394.6",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27264613,
            "range": "± 2809606.82",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 67355280.8,
            "range": "± 4477976.11",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 60039.8,
            "range": "± 778.41",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 79403.51,
            "range": "± 691.16",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 19746.73,
            "range": "± 138.78",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 20281.19,
            "range": "± 93.62",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "8822b914702658ce6b5721544386936962514c0f",
          "message": "docs: document parse_to_value returning None (#54)",
          "timestamp": "2025-10-11T18:07:59-04:00",
          "tree_id": "846691f62f67c047c99e5af23d8ed211b060396e",
          "url": "https://github.com/dprint/jsonc-parser/commit/8822b914702658ce6b5721544386936962514c0f"
        },
        "date": 1760220551858,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44640449,
            "range": "± 1138696.81",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 26799640.5,
            "range": "± 1671095.7",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 63551280.5,
            "range": "± 2412616.24",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 60042.68,
            "range": "± 418.5",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 79547.6,
            "range": "± 715.7",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 21148.06,
            "range": "± 171.67",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 21692.36,
            "range": "± 214.31",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "3aacc5b89210e42b3e22f54d98f58901534e87a6",
          "message": "docs: fix output for cst example (#55)",
          "timestamp": "2025-10-11T19:33:45-04:00",
          "tree_id": "97d68fd6ae5e1d6af92801e0cc96ce45239c0f3c",
          "url": "https://github.com/dprint/jsonc-parser/commit/3aacc5b89210e42b3e22f54d98f58901534e87a6"
        },
        "date": 1760225698244,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44999977.9,
            "range": "± 1028839.39",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28451533.7,
            "range": "± 3103353.07",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 68398367.2,
            "range": "± 1946619.98",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 66357.78,
            "range": "± 1289.38",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82029.79,
            "range": "± 1236.28",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 20016.36,
            "range": "± 205.91",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 20226.84,
            "range": "± 268.6",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "095cd2a49237ddc0f8a04448f9b97b1b18e11557",
          "message": "feat(cst): add `to_serde_value()` for converting a CST node to a `serde_json::Value` (#56)",
          "timestamp": "2025-10-19T16:42:59-04:00",
          "tree_id": "7b2e4e6be8816be17166c867c58e5799b1f6ac39",
          "url": "https://github.com/dprint/jsonc-parser/commit/095cd2a49237ddc0f8a04448f9b97b1b18e11557"
        },
        "date": 1760906659109,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44107073.6,
            "range": "± 2379190.04",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27664179.7,
            "range": "± 1938869.63",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 67419839.2,
            "range": "± 1832121.98",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 62508.01,
            "range": "± 584.92",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 80991,
            "range": "± 709.98",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 21440.41,
            "range": "± 338.79",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 21932.23,
            "range": "± 213.5",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6c4221d1258313ba916969826e8ea877f4ce29f8",
          "message": "fix: support hexadecimal numbers and words with underscores (#57)",
          "timestamp": "2025-10-19T17:03:08-04:00",
          "tree_id": "b37089523376183f6db6f47273c86f8bf2830848",
          "url": "https://github.com/dprint/jsonc-parser/commit/6c4221d1258313ba916969826e8ea877f4ce29f8"
        },
        "date": 1760907877039,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 46143833.8,
            "range": "± 1988357.28",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29148038.8,
            "range": "± 3350797.38",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 68876217.1,
            "range": "± 3345395.36",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 61899.96,
            "range": "± 629.61",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 80658.65,
            "range": "± 1098.49",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 19664.36,
            "range": "± 1500.14",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 21676.71,
            "range": "± 176.44",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "b35344b35c6d06edb4fdecf217453754d6b05dc1",
          "message": "fix: support numbers with plus sign at start (#58)",
          "timestamp": "2025-10-19T17:14:20-04:00",
          "tree_id": "ab67e90ae87fceabdd2609244c5e0c7366fbe63d",
          "url": "https://github.com/dprint/jsonc-parser/commit/b35344b35c6d06edb4fdecf217453754d6b05dc1"
        },
        "date": 1760908545181,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 47038358.1,
            "range": "± 1736784.04",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28186715.1,
            "range": "± 1457301.6",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 68867343.8,
            "range": "± 2338770.27",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 64537.09,
            "range": "± 852.1",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83184.72,
            "range": "± 1569.3",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22091.35,
            "range": "± 228.73",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22585.67,
            "range": "± 334.75",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "52b0ca71186359356de2864dc5987c7509d91401",
          "message": "0.27.0",
          "timestamp": "2025-10-19T21:15:16Z",
          "tree_id": "63cf72e17196e44ed2e4475858af7a9cdc4a7bca",
          "url": "https://github.com/dprint/jsonc-parser/commit/52b0ca71186359356de2864dc5987c7509d91401"
        },
        "date": 1760908600661,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 46649544.8,
            "range": "± 1569791.67",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28350625.2,
            "range": "± 2754555",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 69632477.6,
            "range": "± 3243528.27",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 65955.11,
            "range": "± 721.48",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 84772.08,
            "range": "± 840.81",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22169.88,
            "range": "± 204.27",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22630.14,
            "range": "± 282.47",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "marcoconcettorudilosso@gmail.com",
            "name": "Marco Concetto Rudilosso",
            "username": "Maaarcocr"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d9e943083fd244e3a546f7fa0544737fefa64911",
          "message": "fix: support UTF-16 surrogate pairs in unicode escape sequences (#59)",
          "timestamp": "2025-11-12T10:27:37-05:00",
          "tree_id": "b35301ca98f70eeaa254daed388fce6ef77d0d3c",
          "url": "https://github.com/dprint/jsonc-parser/commit/d9e943083fd244e3a546f7fa0544737fefa64911"
        },
        "date": 1762961337632,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45726170.8,
            "range": "± 640910.55",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 31033960,
            "range": "± 2891167.43",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 69261873.8,
            "range": "± 1193238.49",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63711.25,
            "range": "± 765.42",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82808.22,
            "range": "± 1138.08",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22073.21,
            "range": "± 243.99",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22610.01,
            "range": "± 160.03",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "83e255339675e7f6974236e97e3b98bc62e2af13",
          "message": "refactor: extract parse_hex_char function (#60)",
          "timestamp": "2025-11-12T10:58:59-05:00",
          "tree_id": "df941875ff8b0b979503b52f76bcd445ca6721d1",
          "url": "https://github.com/dprint/jsonc-parser/commit/83e255339675e7f6974236e97e3b98bc62e2af13"
        },
        "date": 1762963216079,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44903057.8,
            "range": "± 2006797.05",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27890576.9,
            "range": "± 2846947.19",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 65880656.2,
            "range": "± 4109816.66",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 62245.48,
            "range": "± 776.36",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83111.14,
            "range": "± 940.08",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 21924.63,
            "range": "± 192.05",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22426.29,
            "range": "± 195.86",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "1d74daf5e09f6d8ed863739de9fab2dbe30dc563",
          "message": "0.27.1",
          "timestamp": "2025-11-12T16:00:05Z",
          "tree_id": "313b0aa9f1aa052f46a4dc1ea384a9ca8469ca47",
          "url": "https://github.com/dprint/jsonc-parser/commit/1d74daf5e09f6d8ed863739de9fab2dbe30dc563"
        },
        "date": 1762963279936,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45200790,
            "range": "± 1507079.71",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27759867.5,
            "range": "± 2616540.62",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 67596830.9,
            "range": "± 5154383.94",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63730.74,
            "range": "± 971.19",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 84535.28,
            "range": "± 982.06",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 21979.99,
            "range": "± 330.77",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22612.6,
            "range": "± 256.96",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d9bf04edbb1edd13af63d9c6750e06ddce33e1c6",
          "message": "feat: add more conditional parse options (#61)",
          "timestamp": "2025-11-26T22:04:34-05:00",
          "tree_id": "67fc5230288ab04f3a00240403481b2a556de89b",
          "url": "https://github.com/dprint/jsonc-parser/commit/d9bf04edbb1edd13af63d9c6750e06ddce33e1c6"
        },
        "date": 1764212747797,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 44932177.4,
            "range": "± 1273552.28",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 25925206.4,
            "range": "± 1982983.23",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 69697529.1,
            "range": "± 3324769.78",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 60452.96,
            "range": "± 673.91",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 80441.91,
            "range": "± 1125.67",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 19661.3,
            "range": "± 100.34",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 20219.1,
            "range": "± 182.42",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "52c30c509dec50ee751e4a66754357eb02e3c5dd",
          "message": "docs: move readme examples to rustdoc (#62)",
          "timestamp": "2025-11-26T22:31:12-05:00",
          "tree_id": "27ce47a41cef9fe1bebe148281418cf1104f8d18",
          "url": "https://github.com/dprint/jsonc-parser/commit/52c30c509dec50ee751e4a66754357eb02e3c5dd"
        },
        "date": 1764214352398,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 47251154.6,
            "range": "± 821980.37",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 30948794.9,
            "range": "± 1794474.33",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 70157858.7,
            "range": "± 1404547.23",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 64275.12,
            "range": "± 805.99",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 86473.92,
            "range": "± 879.32",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 19944.61,
            "range": "± 166.17",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 21967.44,
            "range": "± 126.36",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "15702f03545119258ee2e2c90272e13b6dc61e77",
          "message": "0.28.0",
          "timestamp": "2025-11-27T03:31:48Z",
          "tree_id": "1fe436f6704e0c2739aecf8f09d04d2cba647ce6",
          "url": "https://github.com/dprint/jsonc-parser/commit/15702f03545119258ee2e2c90272e13b6dc61e77"
        },
        "date": 1764214382033,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45359467.4,
            "range": "± 1357533.92",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28826315.3,
            "range": "± 3538626.14",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 67433242.1,
            "range": "± 2069264.03",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 62820.75,
            "range": "± 558.63",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82111.01,
            "range": "± 1627.2",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 19642.75,
            "range": "± 240.98",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 21668.68,
            "range": "± 1735.1",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "eff611ea1a1d1a166fbb35996431dce9bd1ccf2a",
          "message": "feat: add `allow_missing_commas` property to `ParseOptions` (#63)",
          "timestamp": "2026-01-10T17:47:16-05:00",
          "tree_id": "a37d568501fb156b0feb125f011f86f99dd417f1",
          "url": "https://github.com/dprint/jsonc-parser/commit/eff611ea1a1d1a166fbb35996431dce9bd1ccf2a"
        },
        "date": 1768085316390,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 46025058,
            "range": "± 1025194.78",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29069750.8,
            "range": "± 2311211.78",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 69577850.4,
            "range": "± 3047039.76",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 64205.7,
            "range": "± 688.71",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83171.84,
            "range": "± 1294.2",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22009.64,
            "range": "± 210.06",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22418.18,
            "range": "± 349.08",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "d2371598f36f9e6283347d5332cccb75d2d705b6",
          "message": "0.29.0",
          "timestamp": "2026-01-10T22:47:51Z",
          "tree_id": "60178c1832c0c2858ec6406d5eecf2e5efaee066",
          "url": "https://github.com/dprint/jsonc-parser/commit/d2371598f36f9e6283347d5332cccb75d2d705b6"
        },
        "date": 1768085353694,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 48514686.6,
            "range": "± 1213687.22",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 30983533.3,
            "range": "± 2581641.61",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 71913805,
            "range": "± 3142471.69",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 64728.1,
            "range": "± 724.29",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83886.72,
            "range": "± 1559.82",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22050.75,
            "range": "± 223.82",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22573.01,
            "range": "± 330.66",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "46524979+mitahantahankintunkis@users.noreply.github.com",
            "name": "mitahantahankintunkis",
            "username": "mitahantahankintunkis"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "8c4e6bd5df0ab905ccd8ffaaca498ac7d6c26996",
          "message": "fix: add maximum recursion depth (#65)",
          "timestamp": "2026-03-17T16:37:55-04:00",
          "tree_id": "de0931f71d249f164573b06964cd01e9ab3b90d6",
          "url": "https://github.com/dprint/jsonc-parser/commit/8c4e6bd5df0ab905ccd8ffaaca498ac7d6c26996"
        },
        "date": 1773779955370,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 46452691.4,
            "range": "± 1247558.31",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 31939585.9,
            "range": "± 3852476.52",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 70466735,
            "range": "± 2693964.07",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63228.02,
            "range": "± 3748.72",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 82788.81,
            "range": "± 1492.23",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22001.15,
            "range": "± 843.51",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22640.71,
            "range": "± 360.75",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "2239abf0c8a6158ed0e23d3ff3879b5fdb735afb",
          "message": "0.30.0",
          "timestamp": "2026-03-17T20:38:44Z",
          "tree_id": "ec54e7d2c65b9b6a8c5645abbec9ba41ff89dfbb",
          "url": "https://github.com/dprint/jsonc-parser/commit/2239abf0c8a6158ed0e23d3ff3879b5fdb735afb"
        },
        "date": 1773780007526,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 47478892.4,
            "range": "± 924224.86",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 32736744.6,
            "range": "± 3002611.16",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 69270003.1,
            "range": "± 1590614.05",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 63116.89,
            "range": "± 807.54",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 83283.45,
            "range": "± 414.18",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 22033.25,
            "range": "± 89.21",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 22598.84,
            "range": "± 364.82",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "891f7646542fce50374dd2878e4d1fd4e17ce653",
          "message": "feat: support deserializing to concrete types (#66)",
          "timestamp": "2026-03-19T18:16:25-04:00",
          "tree_id": "46c2fcdad83e9f39fc62926fc399ed24d743f585",
          "url": "https://github.com/dprint/jsonc-parser/commit/891f7646542fce50374dd2878e4d1fd4e17ce653"
        },
        "date": 1773958667324,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 45015146.5,
            "range": "± 2732747.35",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 30108094.8,
            "range": "± 5966222.36",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 67466040.4,
            "range": "± 4447283.84",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 61011.43,
            "range": "± 460.39",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 80016.71,
            "range": "± 1432.79",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 19748.44,
            "range": "± 439.49",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 20262.11,
            "range": "± 156.05",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c4c7b9f41e144d2e3a52bab120ec978b1d03dfd9",
          "message": "perf: work with byte indexes in the scanner (#67)",
          "timestamp": "2026-03-19T19:02:41-04:00",
          "tree_id": "8f5d78e3439a46cc6b1b232a589ef0a649fd8667",
          "url": "https://github.com/dprint/jsonc-parser/commit/c4c7b9f41e144d2e3a52bab120ec978b1d03dfd9"
        },
        "date": 1773961428365,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 29787854.5,
            "range": "± 1436782.81",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 31230791.3,
            "range": "± 4825036.58",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 53410594,
            "range": "± 5908943.75",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 31922.4,
            "range": "± 798.63",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 52415.99,
            "range": "± 1069.92",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5874.4,
            "range": "± 182.53",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 6389.98,
            "range": "± 66.13",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6f27ec59d4b883146379826c9ea84423fa2db444",
          "message": "perf: add separate parser in `parse_to_value` (#68)",
          "timestamp": "2026-03-19T19:11:36-04:00",
          "tree_id": "726833cd30d293be632b3709efa89156ad8fdafd",
          "url": "https://github.com/dprint/jsonc-parser/commit/6f27ec59d4b883146379826c9ea84423fa2db444"
        },
        "date": 1773961956532,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 27142296.1,
            "range": "± 1624736.54",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28523733,
            "range": "± 2134363.4",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 35536648.7,
            "range": "± 3042183.39",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28576.61,
            "range": "± 328.06",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 49750.34,
            "range": "± 390.5",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5220.23,
            "range": "± 222.19",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5082.68,
            "range": "± 131.21",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2e459f772cffdc2a4cef5bfb3bc39d36f5d4d9fa",
          "message": "perf: improve serde deserialization performance (#69)",
          "timestamp": "2026-03-19T19:41:01-04:00",
          "tree_id": "dd09ba2c8fa6b6995275d4b2e204da3985d6a3a9",
          "url": "https://github.com/dprint/jsonc-parser/commit/2e459f772cffdc2a4cef5bfb3bc39d36f5d4d9fa"
        },
        "date": 1773963739394,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 27922559,
            "range": "± 661745.72",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28266982,
            "range": "± 2563441.56",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 35915654,
            "range": "± 2186625.65",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 38841739.9,
            "range": "± 3408029.71",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28190.67,
            "range": "± 591.54",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 46311.64,
            "range": "± 754.80",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 51770.2,
            "range": "± 1658.8",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5119.55,
            "range": "± 155.77",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4975.9,
            "range": "± 215.95",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5032.48,
            "range": "± 151.4",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "9f06ae1876066308910ca9b60e2179b333b23ad0",
          "message": "chore: add benchmarks to readme (#70)",
          "timestamp": "2026-03-19T20:30:33-04:00",
          "tree_id": "5c9d516bcd534696b5f7cb8f7d6392f0a93fb0d1",
          "url": "https://github.com/dprint/jsonc-parser/commit/9f06ae1876066308910ca9b60e2179b333b23ad0"
        },
        "date": 1773966714517,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 28136917.3,
            "range": "± 1143410.19",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29383296.8,
            "range": "± 1317605.71",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 37516393.9,
            "range": "± 1617455.3",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 40264279.5,
            "range": "± 1130673.71",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 23332.12,
            "range": "± 240.66",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 36635.72,
            "range": "± 5395.56",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 48022.92,
            "range": "± 498.53",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4566.37,
            "range": "± 61.41",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4493.79,
            "range": "± 29.74",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4570.19,
            "range": "± 93.76",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "befacc3409e9014a4adf350f261a050e68a2e9b6",
          "message": "chore: remove default features (#71)",
          "timestamp": "2026-03-19T20:33:53-04:00",
          "tree_id": "98589dc4196e94bad48bfeefd220afc70d437228",
          "url": "https://github.com/dprint/jsonc-parser/commit/befacc3409e9014a4adf350f261a050e68a2e9b6"
        },
        "date": 1773966911519,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 27094439,
            "range": "± 1931998.6",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27417784.5,
            "range": "± 2450469.16",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 35209473.8,
            "range": "± 2017051.69",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 36934808.5,
            "range": "± 2256390.29",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 27790.41,
            "range": "± 593.52",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 45783.88,
            "range": "± 316.05",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 52689.73,
            "range": "± 423.45",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5085.46,
            "range": "± 214.42",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4952.89,
            "range": "± 145.63",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5068.05,
            "range": "± 137.7",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "7c5ad49ed17e2ca2b3e514f9fef1a27fd6f15e3a",
          "message": "0.31.0",
          "timestamp": "2026-03-20T00:34:26Z",
          "tree_id": "7d1b081e6607ce70c69ca0b57bca105f692c1cd3",
          "url": "https://github.com/dprint/jsonc-parser/commit/7c5ad49ed17e2ca2b3e514f9fef1a27fd6f15e3a"
        },
        "date": 1773966941131,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 29284776.1,
            "range": "± 843444.43",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 30314421.8,
            "range": "± 3280010.55",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 38429898.8,
            "range": "± 2880778.74",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 39677618,
            "range": "± 3170921.47",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 27838.98,
            "range": "± 407.37",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 45142.57,
            "range": "± 626.86",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 52146.77,
            "range": "± 655.73",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5125.2,
            "range": "± 357.6",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5004.27,
            "range": "± 389",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5113.63,
            "range": "± 249.86",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "a07e2cf983582d1801227cc4bfe80f986d762e9a",
          "message": "feat(BREAKING): make `parse_to_serde_value` not return an `Option` (#72)",
          "timestamp": "2026-03-20T09:35:25-04:00",
          "tree_id": "634b988815c48d6afe2609063d98580d4c9b939c",
          "url": "https://github.com/dprint/jsonc-parser/commit/a07e2cf983582d1801227cc4bfe80f986d762e9a"
        },
        "date": 1774013802560,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 27193309.3,
            "range": "± 1856734.03",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27884777.7,
            "range": "± 8089817.01",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 41521246.6,
            "range": "± 7584395.33",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 37488440,
            "range": "± 6276730.76",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28768.07,
            "range": "± 298.35",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 47650.59,
            "range": "± 448.06",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 52620.42,
            "range": "± 806.14",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5319.56,
            "range": "± 270.01",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5232.3,
            "range": "± 285.7",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5275.07,
            "range": "± 214.33",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "737405210f6432b780600f91aa024794b94ef3ef",
          "message": "0.32.0",
          "timestamp": "2026-03-20T13:36:02Z",
          "tree_id": "4350002fc5fecdfe0391263b15778e2de9aa6599",
          "url": "https://github.com/dprint/jsonc-parser/commit/737405210f6432b780600f91aa024794b94ef3ef"
        },
        "date": 1774013837867,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 27637954.4,
            "range": "± 1086319.76",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27555554.2,
            "range": "± 2167961.39",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 36438281.9,
            "range": "± 2393298.41",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 39159717.3,
            "range": "± 4366543.91",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28611.97,
            "range": "± 257.71",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 47061.17,
            "range": "± 989.81",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 52556.85,
            "range": "± 702.17",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5317.38,
            "range": "± 322.75",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5201.05,
            "range": "± 167.41",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5290.24,
            "range": "± 181.35",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "4e4cd44bd7604225eb352e647688ff3fcccfc06e",
          "message": "fix: correct range end on error in some cases (#73)",
          "timestamp": "2026-03-20T10:11:40-04:00",
          "tree_id": "11fa3809cfd453f77737e5ba9d22e95b8aca7c54",
          "url": "https://github.com/dprint/jsonc-parser/commit/4e4cd44bd7604225eb352e647688ff3fcccfc06e"
        },
        "date": 1774015978174,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 26978137.1,
            "range": "± 1896751.96",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 26252561.1,
            "range": "± 3831987.88",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 35042551.8,
            "range": "± 3536337.12",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 39637640,
            "range": "± 2650718.36",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 23440.76,
            "range": "± 1070.79",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 37412.36,
            "range": "± 345.61",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 48580.2,
            "range": "± 985.7",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4536.81,
            "range": "± 44.54",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4504.33,
            "range": "± 52.15",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4606.29,
            "range": "± 36.53",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "7128d44e441355719c3976cc319849035cecefc9",
          "message": "0.32.1",
          "timestamp": "2026-03-20T14:26:22Z",
          "tree_id": "c50e0df5f74a163c2fa78a3698208724db0b009c",
          "url": "https://github.com/dprint/jsonc-parser/commit/7128d44e441355719c3976cc319849035cecefc9"
        },
        "date": 1774016861115,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 29063650.8,
            "range": "± 1165259.84",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29621579.1,
            "range": "± 3125472.43",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 38621019.8,
            "range": "± 2108564.98",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 40352312.2,
            "range": "± 3833328.99",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28650.57,
            "range": "± 29025.45",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 46757.95,
            "range": "± 634.79",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 51923.4,
            "range": "± 445.15",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5073.14,
            "range": "± 93.03",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4954.81,
            "range": "± 34.07",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5086.81,
            "range": "± 98.97",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6e5d365ea13fa637d1e3af5a3008eea36a6e7d90",
          "message": "fix(serde): handle tuples (#75)\n\nCo-authored-by: elrafoon <elrafoon@users.noreply.github.com>",
          "timestamp": "2026-04-02T10:47:22-04:00",
          "tree_id": "83f0f20bcfa927a8844771be9e9f985daee1b8e9",
          "url": "https://github.com/dprint/jsonc-parser/commit/6e5d365ea13fa637d1e3af5a3008eea36a6e7d90"
        },
        "date": 1775141325240,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 28573331.7,
            "range": "± 862506.33",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 30676837.4,
            "range": "± 1630648.26",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 38292023.9,
            "range": "± 1426055.99",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 41020487.9,
            "range": "± 1648748.05",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 27960.87,
            "range": "± 257.19",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 46127.62,
            "range": "± 1024.95",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 51584.61,
            "range": "± 1362.38",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5100.71,
            "range": "± 105.92",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4967.99,
            "range": "± 170.4",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5102.25,
            "range": "± 71.09",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "06a8e48ad3b0b43b9ad61a7b71a2115c207c46a6",
          "message": "0.32.2",
          "timestamp": "2026-04-02T14:48:09Z",
          "tree_id": "0237303a1e04746228e20220158c1eab69433f49",
          "url": "https://github.com/dprint/jsonc-parser/commit/06a8e48ad3b0b43b9ad61a7b71a2115c207c46a6"
        },
        "date": 1775141369576,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 28530450.6,
            "range": "± 1352751.94",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29198168.7,
            "range": "± 4484253.06",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 37912430.7,
            "range": "± 2995751.21",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 40869263.9,
            "range": "± 4117931.43",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 27951.92,
            "range": "± 292.13",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 45525.38,
            "range": "± 562.8",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 51691.36,
            "range": "± 858.94",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5097.85,
            "range": "± 45.89",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4980.36,
            "range": "± 300.62",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5788.37,
            "range": "± 750.55",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2bbf10f8f8235b9b4e35ea3a8d5ee0d83ee85701",
          "message": "chore: add security policy (#76)",
          "timestamp": "2026-04-02T14:28:35-04:00",
          "tree_id": "b8d1523f1b8df1cb9a4b2fe4033fd1da5d81bae0",
          "url": "https://github.com/dprint/jsonc-parser/commit/2bbf10f8f8235b9b4e35ea3a8d5ee0d83ee85701"
        },
        "date": 1775154601071,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 29447900.5,
            "range": "± 620487.23",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 33333063.2,
            "range": "± 1836315.46",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 39286011.8,
            "range": "± 1869098.92",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 42520952.6,
            "range": "± 2029897.21",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28284.31,
            "range": "± 437.52",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 44051.88,
            "range": "± 543.52",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 51374.94,
            "range": "± 1018.8",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5072.3,
            "range": "± 96.03",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4951.01,
            "range": "± 42.33",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5065.64,
            "range": "± 49.28",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "name": "dprint",
            "username": "dprint"
          },
          "committer": {
            "name": "dprint",
            "username": "dprint"
          },
          "id": "40c4b3795e7b019612d97f60be1001701d377cae",
          "message": "chore: add security policy",
          "timestamp": "2026-04-02T14:48:13Z",
          "url": "https://github.com/dprint/jsonc-parser/pull/76/commits/40c4b3795e7b019612d97f60be1001701d377cae"
        },
        "date": 1775154622414,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 30048340,
            "range": "± 1972831.92",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 33744394.3,
            "range": "± 4085633.35",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 40047433.8,
            "range": "± 5061563.11",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 37831505.2,
            "range": "± 4395985.17",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28336.22,
            "range": "± 312.51",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 44987.02,
            "range": "± 1554.4",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 51245.44,
            "range": "± 575.6",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5090.77,
            "range": "± 139.26",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4943.75,
            "range": "± 5990.73",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5083.87,
            "range": "± 88.63",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "trim21.me@gmail.com",
            "name": "Trim21",
            "username": "trim21"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "efac9a16d12adf1775bae7d3c0f65dee917cdc19",
          "message": "fix(cst): properly escape backslashes and control characters in CstStringLit::new_escaped (#77)",
          "timestamp": "2026-04-06T11:48:41-04:00",
          "tree_id": "7b23dd018a53eb2f9d62ad50176826a3ee861571",
          "url": "https://github.com/dprint/jsonc-parser/commit/efac9a16d12adf1775bae7d3c0f65dee917cdc19"
        },
        "date": 1775490597399,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 26902440.7,
            "range": "± 1192837.89",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27596778.4,
            "range": "± 2145299.48",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 35721948.5,
            "range": "± 2317049.44",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 37488167.9,
            "range": "± 4604703.25",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28558.4,
            "range": "± 1035.47",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 45961.59,
            "range": "± 644.93",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 52176.89,
            "range": "± 766.44",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5711.38,
            "range": "± 79.3",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5577.47,
            "range": "± 60.15",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5688.68,
            "range": "± 80.52",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "8091414522f070f1ff57eca57fbbdbcd1e6bf835",
          "message": "0.32.3",
          "timestamp": "2026-04-06T15:49:18Z",
          "tree_id": "c41fd9dcab66fc2233a28d7fee28a5e0acdfcafe",
          "url": "https://github.com/dprint/jsonc-parser/commit/8091414522f070f1ff57eca57fbbdbcd1e6bf835"
        },
        "date": 1775490632461,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 27020360.7,
            "range": "± 1518490.85",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28555712.4,
            "range": "± 2998448.27",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 36293222.4,
            "range": "± 3045784.52",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 37272382.8,
            "range": "± 2483883.58",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28439.38,
            "range": "± 425.33",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 47058.34,
            "range": "± 697.6",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 52916.77,
            "range": "± 578.31",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5709.69,
            "range": "± 47.61",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5579.56,
            "range": "± 52.34",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5689.88,
            "range": "± 182.18",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "13ba6f7d458d9fc5f0240dbfbeb64584ddc97108",
          "message": "fix(cst): indent accidentally inserted as string literal instead of as whitespace (#79)",
          "timestamp": "2026-05-10T12:08:26-04:00",
          "tree_id": "25a3ba4a750a31d5bec78b974d108102719817c9",
          "url": "https://github.com/dprint/jsonc-parser/commit/13ba6f7d458d9fc5f0240dbfbeb64584ddc97108"
        },
        "date": 1778429390308,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 30189815.4,
            "range": "± 1262876.11",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29637348.7,
            "range": "± 3233694.14",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 40479891.5,
            "range": "± 2263871.75",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 42278743.6,
            "range": "± 2613119.19",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28683.68,
            "range": "± 1293.17",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 47607.02,
            "range": "± 1545.47",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 53837.54,
            "range": "± 2236.4",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5090.15,
            "range": "± 150.74",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5138.7,
            "range": "± 303.96",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5090.67,
            "range": "± 230.93",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "f49b295ea3036ecfffdd6a464df1e6c4286e2906",
          "message": "0.32.4",
          "timestamp": "2026-05-10T16:09:01Z",
          "tree_id": "89d2bb92cb7aa7fc84cc8cc70ae19b40bdb70528",
          "url": "https://github.com/dprint/jsonc-parser/commit/f49b295ea3036ecfffdd6a464df1e6c4286e2906"
        },
        "date": 1778429436776,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 33768548.3,
            "range": "± 932905.04",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 39854105.4,
            "range": "± 1850581.17",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 48182903.5,
            "range": "± 1589457.63",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 53046687,
            "range": "± 1261383.93",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 24764.85,
            "range": "± 289.84",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 37762.99,
            "range": "± 696.58",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 50351.77,
            "range": "± 668.93",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4683.1,
            "range": "± 50.01",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4684.69,
            "range": "± 107.84",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4723.51,
            "range": "± 66.38",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "ab679c03cb6641ef379a9d6d7d7093480e0d5ebf",
          "message": "perf(BREAKING): `parse_to_value` - borrow object keys with `Cow<'a, str>` to avoid per-property allocation (#80)",
          "timestamp": "2026-07-07T09:59:58-04:00",
          "tree_id": "e51ead056547ede09877c893c9c2973c84045165",
          "url": "https://github.com/dprint/jsonc-parser/commit/ab679c03cb6641ef379a9d6d7d7093480e0d5ebf"
        },
        "date": 1783432892970,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 31200215.5,
            "range": "± 813828.68",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 32448393.6,
            "range": "± 1172587.64",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 42384351.5,
            "range": "± 1286608.25",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 32601401.5,
            "range": "± 463490.43",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 19933866.8,
            "range": "± 332726.87",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28161.62,
            "range": "± 515.48",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 47401.99,
            "range": "± 1091.41",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 41942.97,
            "range": "± 466.18",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5797.52,
            "range": "± 66.35",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5702.58,
            "range": "± 58.54",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5793.48,
            "range": "± 123.99",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6923687d2d798a791a7718a198d8c1a1a481eb2a",
          "message": "perf(serde): borrow object keys during deserialization to avoid per-key allocation (#81)",
          "timestamp": "2026-07-07T10:36:50-04:00",
          "tree_id": "7835ee2b578cd634107acbc71af9d4909c154def",
          "url": "https://github.com/dprint/jsonc-parser/commit/6923687d2d798a791a7718a198d8c1a1a481eb2a"
        },
        "date": 1783435096741,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 27831941.4,
            "range": "± 2083916.85",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27967077.7,
            "range": "± 1883460.36",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 37155836.1,
            "range": "± 2825365.11",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 31051646.9,
            "range": "± 1230217.73",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 11109029.3,
            "range": "± 232644.05",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 16800553.6,
            "range": "± 1134944.42",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 24108.49,
            "range": "± 453.96",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 35504.21,
            "range": "± 409.29",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 37595.19,
            "range": "± 698.5",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4668.79,
            "range": "± 67.96",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4535.22,
            "range": "± 32.91",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4558.37,
            "range": "± 96.02",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2f578b2602f9f1dde2b6c791bb268ef3e1fc1732",
          "message": "perf: optional `fast_hash` feature for a faster (non-DoS-resistant) hasher (#82)",
          "timestamp": "2026-07-07T10:55:38-04:00",
          "tree_id": "22df57efbc1c717dcdbe53abb841a20090c9ee6c",
          "url": "https://github.com/dprint/jsonc-parser/commit/2f578b2602f9f1dde2b6c791bb268ef3e1fc1732"
        },
        "date": 1783436220625,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 28094792.8,
            "range": "± 1549547.28",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 26692545.9,
            "range": "± 2094466.6",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 36118744.5,
            "range": "± 1914918.02",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 29549151.3,
            "range": "± 1283602.24",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 12767984.4,
            "range": "± 77562.55",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 17930516.1,
            "range": "± 1141709.66",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 29339.4,
            "range": "± 374.7",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 44340.04,
            "range": "± 601.58",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 43264.19,
            "range": "± 901.19",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5287.73,
            "range": "± 137.39",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5058.2,
            "range": "± 185.53",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5228.74,
            "range": "± 219.86",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2f3a4637ee79b1483de1c2555a25ae5151de1f9f",
          "message": "feat(BREAKING): add new wrapped `Map` type (#83)",
          "timestamp": "2026-07-07T11:12:51-04:00",
          "tree_id": "4b6f355e1047cccb7e68eb599d08168599add6bc",
          "url": "https://github.com/dprint/jsonc-parser/commit/2f3a4637ee79b1483de1c2555a25ae5151de1f9f"
        },
        "date": 1783437256190,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 30354302.7,
            "range": "± 1103432.38",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 31538783.4,
            "range": "± 1292132.88",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 40223269.9,
            "range": "± 1648498.61",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 32904307.5,
            "range": "± 574130.32",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 12330024.6,
            "range": "± 197533.4",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 19487221.6,
            "range": "± 855180.74",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28848.37,
            "range": "± 249.14",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 44341.39,
            "range": "± 622.54",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 42324.09,
            "range": "± 537.37",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5391.94,
            "range": "± 51.87",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5196,
            "range": "± 87.86",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5318.41,
            "range": "± 186.73",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "20d89e23b87347c5542d3982fe0da269e1471723",
          "message": "0.33.0",
          "timestamp": "2026-07-07T16:03:17Z",
          "tree_id": "fe197eba3edbb79ab4956903539c26459a3c3893",
          "url": "https://github.com/dprint/jsonc-parser/commit/20d89e23b87347c5542d3982fe0da269e1471723"
        },
        "date": 1783440276029,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 26999177.3,
            "range": "± 1470597.91",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 25703361.4,
            "range": "± 1724624.52",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 35184127.3,
            "range": "± 2217710.96",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 28046025.1,
            "range": "± 1473235.85",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 12477357.7,
            "range": "± 80844.5",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 17725406.6,
            "range": "± 95673.38",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28753.03,
            "range": "± 321.44",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 46729.22,
            "range": "± 1011.16",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 43315.86,
            "range": "± 319.58",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5373.62,
            "range": "± 65.55",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5281.12,
            "range": "± 59.56",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5302.64,
            "range": "± 322.58",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "da396811257dc8956660ec8a2b2a7cde31585a52",
          "message": "fix: `allow_missing_commas: false` was ignored for array elements (#87)",
          "timestamp": "2026-07-26T10:07:12-04:00",
          "tree_id": "1ffc5963f8ce9abde7b04f8d7da181dfefa2d6e7",
          "url": "https://github.com/dprint/jsonc-parser/commit/da396811257dc8956660ec8a2b2a7cde31585a52"
        },
        "date": 1785074922479,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 27824933.7,
            "range": "± 1328149.93",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 27595551.1,
            "range": "± 2460265.53",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 37307452.8,
            "range": "± 3682243.37",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 30659452.3,
            "range": "± 3292070.07",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 12547880.7,
            "range": "± 104419.59",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 18320339.8,
            "range": "± 1564046.56",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28632.18,
            "range": "± 632.73",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 44256.28,
            "range": "± 3185.56",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 42290,
            "range": "± 695.88",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5211.6,
            "range": "± 282.91",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5281.82,
            "range": "± 242.02",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5099.53,
            "range": "± 337.44",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "5c271cc92df210c3031231d5d6ef7da2371dd571",
          "message": "fix(serde): error instead of returning `null` for numbers out of range (#86)",
          "timestamp": "2026-07-26T10:10:14-04:00",
          "tree_id": "da0819d06fd202edfe42b5682d816cefcd2a8ede",
          "url": "https://github.com/dprint/jsonc-parser/commit/5c271cc92df210c3031231d5d6ef7da2371dd571"
        },
        "date": 1785075103017,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 35561755.9,
            "range": "± 2238130.81",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28690827.6,
            "range": "± 3829402.53",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 42100986.2,
            "range": "± 4897884.63",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 35571367.8,
            "range": "± 2739869.47",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 13831063.3,
            "range": "± 283213.32",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 22167646.8,
            "range": "± 1411946.34",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 33990.53,
            "range": "± 416.47",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 44758.92,
            "range": "± 678.47",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 45392.97,
            "range": "± 481.37",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5455.38,
            "range": "± 99.93",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5203.92,
            "range": "± 144.57",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5377.77,
            "range": "± 142.61",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "041f112d0dd6ffb7e181a471c2de5a15e9420b69",
          "message": "0.33.1",
          "timestamp": "2026-07-26T14:11:11Z",
          "tree_id": "bcb058c8b67a4ee1ff4268d3f82fff3f1fd0079c",
          "url": "https://github.com/dprint/jsonc-parser/commit/041f112d0dd6ffb7e181a471c2de5a15e9420b69"
        },
        "date": 1785075161056,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 36248914.9,
            "range": "± 1504046.62",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29887189.5,
            "range": "± 3711292.64",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 42083757.4,
            "range": "± 3769969.61",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 36210834.7,
            "range": "± 2208401.17",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 13903720.6,
            "range": "± 176793.31",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 21429168.3,
            "range": "± 1717049.14",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 33930.05,
            "range": "± 434.04",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 44598.48,
            "range": "± 1858.29",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 45083.6,
            "range": "± 499.36",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5453.01,
            "range": "± 143.18",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5158.97,
            "range": "± 163.91",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5310.37,
            "range": "± 139.82",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d5f3f22ab50f19bf10c1df6175626ee9c6a132ba",
          "message": "feat(cst): sort an object's properties or an array's elements (#88)",
          "timestamp": "2026-09-12T17:09:51-04:00",
          "tree_id": "c931dacb0f03149b4a78070db0f1e8595bcb7f42",
          "url": "https://github.com/dprint/jsonc-parser/commit/d5f3f22ab50f19bf10c1df6175626ee9c6a132ba"
        },
        "date": 1789247476284,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 28918215.1,
            "range": "± 1793026.64",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 29251561.4,
            "range": "± 3010258.88",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 41069213.3,
            "range": "± 2430132.03",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 31417519.2,
            "range": "± 2215730.35",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 12868389.7,
            "range": "± 94255.17",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 18070822.1,
            "range": "± 1410048.87",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 29257.29,
            "range": "± 365.86",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 45691.24,
            "range": "± 657.79",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 42810.15,
            "range": "± 13623.67",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5240.98,
            "range": "± 140.72",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5038.51,
            "range": "± 151.19",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5119.04,
            "range": "± 147.87",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "e6e383704fd9a5b5e14d2de84cab0e3fcf187ecb",
          "message": "0.33.2",
          "timestamp": "2026-09-12T21:10:40Z",
          "tree_id": "ad62215c2d2bb3ff0c0ac8a91a8e3b94003d02a9",
          "url": "https://github.com/dprint/jsonc-parser/commit/e6e383704fd9a5b5e14d2de84cab0e3fcf187ecb"
        },
        "date": 1789247525421,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 28503431.2,
            "range": "± 1918210.97",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 28605693.9,
            "range": "± 3044500.1",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 39575444,
            "range": "± 3821407.93",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 29863004.8,
            "range": "± 3314617.87",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 12747279.5,
            "range": "± 234159.22",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 17606364.9,
            "range": "± 1346289.69",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 29197.87,
            "range": "± 1821.09",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 46006.32,
            "range": "± 590.91",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 42907.35,
            "range": "± 373.76",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5172.08,
            "range": "± 140.19",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5091.15,
            "range": "± 141.76",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5185.02,
            "range": "± 306.04",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "lleemr@gmail.com",
            "name": "leemr",
            "username": "leemr"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "4aff55d73dcf7d2d003127a862c3cb65d8b1b6fb",
          "message": "feat: JSON5 numbers, string escapes and property names (#89)",
          "timestamp": "2026-09-27T12:59:10-04:00",
          "tree_id": "652f9bc5b1bfa7e4633171b438df38acb5278e26",
          "url": "https://github.com/dprint/jsonc-parser/commit/4aff55d73dcf7d2d003127a862c3cb65d8b1b6fb"
        },
        "date": 1790528418889,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 21115646.9,
            "range": "± 215975.1",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 17030169,
            "range": "± 385558.64",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 24647236.7,
            "range": "± 180527.16",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 21411817.8,
            "range": "± 152469.02",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 9424331,
            "range": "± 105856.64",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 13030974.7,
            "range": "± 160277.5",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 21663.32,
            "range": "± 207.95",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 29256.66,
            "range": "± 287.07",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 31248.61,
            "range": "± 356.21",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4089.19,
            "range": "± 115.38",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 3997.57,
            "range": "± 99.01",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4002.07,
            "range": "± 50.98",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "c7d4cf51f772762e00cc22a62b1454e76dfbe5a2",
          "message": "0.34.0",
          "timestamp": "2026-09-27T17:10:19Z",
          "tree_id": "64e7dc4ce3ce36631ad605ce203a148cf95506b7",
          "url": "https://github.com/dprint/jsonc-parser/commit/c7d4cf51f772762e00cc22a62b1454e76dfbe5a2"
        },
        "date": 1790529095296,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 27128712.8,
            "range": "± 1627654.56",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 26650270.7,
            "range": "± 1772681.11",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 36740642.7,
            "range": "± 2053762.1",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 29891005,
            "range": "± 1852554.49",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 12769986.4,
            "range": "± 155424.74",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 17801120.2,
            "range": "± 352696.84",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 29374.27,
            "range": "± 235.51",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 45492.54,
            "range": "± 443.85",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 43653.43,
            "range": "± 430.25",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4985.65,
            "range": "± 202.86",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4918.3,
            "range": "± 385.07",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4989.25,
            "range": "± 218.87",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "bed6a8bffd4b934b3ba385463164b3d0b09b7511",
          "message": "perf: skip the text between escapes in strings instead of going through it a character at a time (#91)",
          "timestamp": "2026-12-04T09:06:05-05:00",
          "tree_id": "ca0c673f89a1f67254c98dc8ca297a46836296ae",
          "url": "https://github.com/dprint/jsonc-parser/commit/bed6a8bffd4b934b3ba385463164b3d0b09b7511"
        },
        "date": 1796393260914,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 41283882.1,
            "range": "± 3143749.36",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 44276967.4,
            "range": "± 1396034.42",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 53022824.9,
            "range": "± 1991623.4",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 30217685,
            "range": "± 839419.77",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 10977935.1,
            "range": "± 179035.91",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 17528942.7,
            "range": "± 1232519.63",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28101.82,
            "range": "± 253.13",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 52919.66,
            "range": "± 809.69",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 40143.7,
            "range": "± 805.55",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4907.38,
            "range": "± 270.11",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4681.76,
            "range": "± 304.35",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4782.62,
            "range": "± 267.3",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "a384ac67d5fead2c126b57cefcb3273d0ee1ebea",
          "message": "0.34.1",
          "timestamp": "2026-12-04T14:06:30Z",
          "tree_id": "df5c6fa4a132158333a2630af2cf0364b9e4332c",
          "url": "https://github.com/dprint/jsonc-parser/commit/a384ac67d5fead2c126b57cefcb3273d0ee1ebea"
        },
        "date": 1796393290556,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 36913403.7,
            "range": "± 3721770.29",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 37196187.8,
            "range": "± 4988455.8",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 44828026,
            "range": "± 9011823.71",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 28258058.7,
            "range": "± 2602211.08",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 7509547.7,
            "range": "± 313326.3",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 15242096.2,
            "range": "± 3550115.11",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 21704.68,
            "range": "± 387.83",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 32989.44,
            "range": "± 625.99",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 28459.48,
            "range": "± 653.51",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 3525.55,
            "range": "± 108.32",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 3283.19,
            "range": "± 101.38",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 3340.88,
            "range": "± 104.12",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "4070730+Grinv@users.noreply.github.com",
            "name": "Konstantin Ostrovskii",
            "username": "Grinv"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "12cf0dad7bebf75019c8d478b08f1885e27677ff",
          "message": "chore: exclude benchmarks from the published crate (#90)",
          "timestamp": "2026-12-04T09:07:06-05:00",
          "tree_id": "bc43480ffd54117becf2a6d3d1e9dfa0d9712517",
          "url": "https://github.com/dprint/jsonc-parser/commit/12cf0dad7bebf75019c8d478b08f1885e27677ff"
        },
        "date": 1796393316946,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 40028128.2,
            "range": "± 2585001.32",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 40363560.6,
            "range": "± 1132035.94",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 47966999.4,
            "range": "± 778326.92",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 27545802.4,
            "range": "± 734784.48",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 8495944.3,
            "range": "± 807799.93",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 14895587.9,
            "range": "± 807304.58",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 24154.65,
            "range": "± 437.9",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 38482.87,
            "range": "± 474.56",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 30814.61,
            "range": "± 1905.13",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 3979.94,
            "range": "± 174.1",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 3738.33,
            "range": "± 139.61",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 3753.65,
            "range": "± 200.33",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "27ad6f7b9103c5ced6986acf52cc6c7c1f71e45a",
          "message": "0.34.2",
          "timestamp": "2026-12-04T14:17:04Z",
          "tree_id": "e3d1beebec6559abca7c8d9e4f0a2f64e826b1ce",
          "url": "https://github.com/dprint/jsonc-parser/commit/27ad6f7b9103c5ced6986acf52cc6c7c1f71e45a"
        },
        "date": 1796393916451,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 40058359.7,
            "range": "± 4073928",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 41684155.5,
            "range": "± 3002837.2",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 51130755.2,
            "range": "± 1762884.23",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 29285977.2,
            "range": "± 1130794.19",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 11289972.7,
            "range": "± 468837.51",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 16823758.8,
            "range": "± 734890.6",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28676.91,
            "range": "± 616.35",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 53588.37,
            "range": "± 652.55",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 39934.93,
            "range": "± 180.52",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4940.13,
            "range": "± 217.65",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4671.39,
            "range": "± 363.29",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4814.05,
            "range": "± 137.72",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e0cff57abc744d175932017d63c8498b065b04b1",
          "message": "chore: format Rust files with the rustfmt plugin instead of exec (#92)",
          "timestamp": "2026-12-08T21:04:02-05:00",
          "tree_id": "1fdc7682e14b992e4e3a275b45fbb58a0083c6c8",
          "url": "https://github.com/dprint/jsonc-parser/commit/e0cff57abc744d175932017d63c8498b065b04b1"
        },
        "date": 1796781937531,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 40630181.3,
            "range": "± 3597325.92",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 41928065.2,
            "range": "± 1440152.86",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 51070826.4,
            "range": "± 1126645.28",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 29345978.7,
            "range": "± 1355884.54",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 10840427.3,
            "range": "± 413643.42",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 16655797.1,
            "range": "± 938100.52",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28598.25,
            "range": "± 296.06",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 52251.5,
            "range": "± 950.79",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 40424.49,
            "range": "± 522.02",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4899.43,
            "range": "± 242.32",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4686.91,
            "range": "± 239.49",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4803.09,
            "range": "± 179.51",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "168034895+1AbdullahButt@users.noreply.github.com",
            "name": "Muhammad Abdullah Butt",
            "username": "1AbdullahButt"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "55692e30c15b7da47bf0c558f6e5a3302aa107db",
          "message": "fix: skip the byte order mark (U+FEFF) as whitespace (#94)",
          "timestamp": "2026-12-25T22:23:15-05:00",
          "tree_id": "6e0262a267f4f47ccc34cbb93a05828a2bca0c1b",
          "url": "https://github.com/dprint/jsonc-parser/commit/55692e30c15b7da47bf0c558f6e5a3302aa107db"
        },
        "date": 1798255495284,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 37349321.9,
            "range": "± 1718375.92",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 38312124,
            "range": "± 1286510.15",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 45298451.2,
            "range": "± 1003816",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 28852023.8,
            "range": "± 2803294.76",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 9901277.5,
            "range": "± 242795.55",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 15423828.8,
            "range": "± 620729.13",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 24720.34,
            "range": "± 428.08",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 45637.39,
            "range": "± 14439.86",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 35025.18,
            "range": "± 709.24",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4711.13,
            "range": "± 123.75",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4521.28,
            "range": "± 1402.67",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4480.01,
            "range": "± 440.62",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "168034895+1AbdullahButt@users.noreply.github.com",
            "name": "Muhammad Abdullah Butt",
            "username": "1AbdullahButt"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "7c6a51b085ca6451264b107cba2f1e1ce2df3ebf",
          "message": "fix: keep hexadecimal numbers past i64 as numbers in serde_json conversion (#93)",
          "timestamp": "2026-12-25T22:25:24-05:00",
          "tree_id": "2f0b1d14fd08eaa4beae5fe703671bef25c8884a",
          "url": "https://github.com/dprint/jsonc-parser/commit/7c6a51b085ca6451264b107cba2f1e1ce2df3ebf"
        },
        "date": 1798255621399,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 40220098,
            "range": "± 3620654.35",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 42978194.1,
            "range": "± 1510217.62",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 52025152.1,
            "range": "± 1065389.36",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 29610997.7,
            "range": "± 982232.47",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 11408444.5,
            "range": "± 176993.87",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 17376855.4,
            "range": "± 1371987.43",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28114.14,
            "range": "± 483.2",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 53744.84,
            "range": "± 794.54",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 40230.98,
            "range": "± 360.26",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5002.6,
            "range": "± 199.36",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4856.11,
            "range": "± 226.94",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4913.63,
            "range": "± 133.21",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "27bd45e67e488befcbb75068c004a1c8c25ec9e0",
          "message": "fix: enforce `allow_comments: false` when collecting comments as tokens (#96)",
          "timestamp": "2026-12-25T22:26:41-05:00",
          "tree_id": "5f29630a4823faf3b2d6ee2b950f4e3d709bd0ed",
          "url": "https://github.com/dprint/jsonc-parser/commit/27bd45e67e488befcbb75068c004a1c8c25ec9e0"
        },
        "date": 1798255685837,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 37631424.4,
            "range": "± 2784666.12",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 38039295.5,
            "range": "± 849699",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 45487688.1,
            "range": "± 1002907.07",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 24506918.3,
            "range": "± 3169026.94",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 8480029.9,
            "range": "± 84045.64",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 13151304,
            "range": "± 877595.95",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 24198.43,
            "range": "± 366.38",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 39132.65,
            "range": "± 996.98",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 30901.18,
            "range": "± 335.23",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 3824.97,
            "range": "± 377.25",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 3706.11,
            "range": "± 165.06",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 3725.59,
            "range": "± 160.6",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "8929547a3bce8ca16888c70b87977b801fc460ab",
          "message": "fix: treat vertical tab (0x0B) as a word boundary in scanner (#97)",
          "timestamp": "2026-12-25T22:32:27-05:00",
          "tree_id": "7fc813f222ced00977ac2b269271251819ad93bc",
          "url": "https://github.com/dprint/jsonc-parser/commit/8929547a3bce8ca16888c70b87977b801fc460ab"
        },
        "date": 1798256049547,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 37081253.3,
            "range": "± 2401990.56",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 37836602.4,
            "range": "± 1025791.8",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 45210860.2,
            "range": "± 1132894.49",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 27919053.7,
            "range": "± 1757776.91",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 10029618.2,
            "range": "± 132864.16",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 15097347.2,
            "range": "± 582163.66",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 25415.63,
            "range": "± 945.28",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 46154.66,
            "range": "± 1188.31",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 35838.33,
            "range": "± 490.6",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4780.89,
            "range": "± 178.62",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4674.09,
            "range": "± 148.4",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4724.35,
            "range": "± 172.6",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "91711641+Paradoxicaly@users.noreply.github.com",
            "name": "Derrick Kwan",
            "username": "Paradoxicaly"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "76a08943481ae1bf4fc41bec3fea448894ab266e",
          "message": "fix: scan unquoted property names like true_count as one word (#98)",
          "timestamp": "2026-12-25T22:44:50-05:00",
          "tree_id": "7b8301e407715920e6969b834ff434ff855c571a",
          "url": "https://github.com/dprint/jsonc-parser/commit/76a08943481ae1bf4fc41bec3fea448894ab266e"
        },
        "date": 1798256788545,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 38121107.7,
            "range": "± 1984043.73",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 38617208.3,
            "range": "± 945276",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 46269262.5,
            "range": "± 770845.6",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 28326603.8,
            "range": "± 1305924.21",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 10411014.2,
            "range": "± 339472.77",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 15019324.2,
            "range": "± 587829.86",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 25522.47,
            "range": "± 215.46",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 46752.46,
            "range": "± 522.79",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 35864.5,
            "range": "± 720.52",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4816.38,
            "range": "± 85.54",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4648.14,
            "range": "± 130.51",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4670.22,
            "range": "± 111.23",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "03ba8f4a56846b87bcf5beb81ae0b288c968ecb7",
          "message": "fix(serde): preserve negative zero (-0) as -0.0 in deserializer (#103)",
          "timestamp": "2026-12-25T23:16:19-05:00",
          "tree_id": "201372c0df143871db263349269be4a864d32c96",
          "url": "https://github.com/dprint/jsonc-parser/commit/03ba8f4a56846b87bcf5beb81ae0b288c968ecb7"
        },
        "date": 1798258658737,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 22412188.9,
            "range": "± 1526247.74",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 20969545.4,
            "range": "± 3211564.54",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 29377389.2,
            "range": "± 4618749.84",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 17771476.7,
            "range": "± 2498137.76",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 8191522.45,
            "range": "± 301750.78",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 10969600.9,
            "range": "± 356047.88",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 18346.24,
            "range": "± 161.57",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 33110.15,
            "range": "± 625.87",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 26237.77,
            "range": "± 419.97",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 3616.32,
            "range": "± 39.37",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 3545.98,
            "range": "± 423.17",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 3572.14,
            "range": "± 69.28",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "a2f533dfac4569f33478f2647b483e6379f29264",
          "message": "fix: move serde derive to dev-dependencies, enable serde doctests, and fix rustdoc and clippy warnings (#124)",
          "timestamp": "2026-12-26T11:43:11-05:00",
          "tree_id": "6e2d7c003b0a1312c6ac162b04be733113994f36",
          "url": "https://github.com/dprint/jsonc-parser/commit/a2f533dfac4569f33478f2647b483e6379f29264"
        },
        "date": 1798303515820,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 39613187.3,
            "range": "± 3054193.83",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 38825251.9,
            "range": "± 982643.79",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 49009872.6,
            "range": "± 3349669.19",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 27671717.2,
            "range": "± 409671.94",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 9955074.7,
            "range": "± 106183.63",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 16179035.8,
            "range": "± 1055289.57",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 24123.71,
            "range": "± 511.06",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 39543.02,
            "range": "± 1590.96",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 32886.45,
            "range": "± 454.65",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 3878.23,
            "range": "± 183.66",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 3750.53,
            "range": "± 222.04",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 3840.78,
            "range": "± 88.43",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "7483f93d5d66625821b6ca3841b2213b4ff802f2",
          "message": "fix(BREAKING): use dep: syntax for preserve_order and error_unicode_width features (#126)",
          "timestamp": "2026-12-26T12:08:32-05:00",
          "tree_id": "69b79b018f4dedab91d9b7673b0e680dfeaed9da",
          "url": "https://github.com/dprint/jsonc-parser/commit/7483f93d5d66625821b6ca3841b2213b4ff802f2"
        },
        "date": 1798305021264,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 38840515.6,
            "range": "± 2880629.8",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 40039670.3,
            "range": "± 1175332.09",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 52703419,
            "range": "± 2005860.81",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 27429218.8,
            "range": "± 670414.91",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 12463939.8,
            "range": "± 335554.82",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 16789024,
            "range": "± 159279.22",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 28703.64,
            "range": "± 800.83",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 57694.92,
            "range": "± 669.49",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 41837.66,
            "range": "± 375.65",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4930.01,
            "range": "± 53.31",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5042.65,
            "range": "± 356.76",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5067.5,
            "range": "± 177.07",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2f3acb85a7c81b67819e8630294a3a25b8e3caf2",
          "message": "fix(serde): fix map key dispatch, float key overflow, and enum variant borrowing (#133)",
          "timestamp": "2026-12-26T19:11:33-05:00",
          "tree_id": "b2b0ac2f02bd41ddfda7116740bdb7d7f5ea504d",
          "url": "https://github.com/dprint/jsonc-parser/commit/2f3acb85a7c81b67819e8630294a3a25b8e3caf2"
        },
        "date": 1798330412449,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 35175500.9,
            "range": "± 1967468.92",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 36679102.6,
            "range": "± 772339.51",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 49214589.6,
            "range": "± 948248.16",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 30075634.8,
            "range": "± 1270198.89",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 11884647.3,
            "range": "± 293619.91",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 15442930.8,
            "range": "± 1088190.15",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 23584.66,
            "range": "± 298.01",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 50136.55,
            "range": "± 700.59",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 35864.44,
            "range": "± 818.67",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5213.1,
            "range": "± 66.23",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5161.29,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5147.8,
            "range": "± 63.73",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "7665e99db01ca133f2d7eb70229c44766eac3748",
          "message": "feat(cst): back CST with an arena so child handles keep root alive (#161)",
          "timestamp": "2026-12-26T20:33:36-05:00",
          "tree_id": "8e7392bd4186419bb6cb21ef6481076924680c22",
          "url": "https://github.com/dprint/jsonc-parser/commit/7665e99db01ca133f2d7eb70229c44766eac3748"
        },
        "date": 1798335353408,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 40681510.9,
            "range": "± 3177583.41",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 43686540.6,
            "range": "± 2000356.32",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 55815755.8,
            "range": "± 1249942.56",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 30713095.2,
            "range": "± 1318859.95",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 12292577.1,
            "range": "± 63047.05",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 17079802.6,
            "range": "± 1595313.3",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 27870.02,
            "range": "± 1069.95",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 58009.76,
            "range": "± 1166.6",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 39786.72,
            "range": "± 570.19",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 5669.51,
            "range": "± 87.59",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5675.79,
            "range": "± 134.37",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5700.32,
            "range": "± 121.06",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "ced3d29ad4a9d56d700c92988f7fc91595375f38",
          "message": "chore: update dprint plugins (#163)",
          "timestamp": "2026-12-27T11:39:40-05:00",
          "tree_id": "2ae55153943092e3010181b795daec8af568d488",
          "url": "https://github.com/dprint/jsonc-parser/commit/ced3d29ad4a9d56d700c92988f7fc91595375f38"
        },
        "date": 1798389686441,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 39894755.8,
            "range": "± 2486405.97",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 38557264.1,
            "range": "± 618120.18",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 48299783.9,
            "range": "± 893243.07",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 26988108.5,
            "range": "± 701580.17",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 10371991.9,
            "range": "± 154293.85",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 14644150.8,
            "range": "± 540262.57",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 22785.51,
            "range": "± 500.43",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 39599.23,
            "range": "± 1089.09",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 30886.54,
            "range": "± 327.47",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4594.78,
            "range": "± 2698.5",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4474.69,
            "range": "± 64.45",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4438.76,
            "range": "± 63",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "3e63214cb8a26cc36b5b0e60200062fbe9019ba9",
          "message": "ci: publish GitHub release with generated release notes (#164)",
          "timestamp": "2026-12-27T11:54:21-05:00",
          "tree_id": "4fb471524b09d35b7444c31cfc9e03ddeb65bd10",
          "url": "https://github.com/dprint/jsonc-parser/commit/3e63214cb8a26cc36b5b0e60200062fbe9019ba9"
        },
        "date": 1798390547263,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 26235409.6,
            "range": "± 1311940.9",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 23853895.3,
            "range": "± 829722.95",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 33058051.9,
            "range": "± 1589730.93",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 19684870.2,
            "range": "± 567573.85",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 9782805.4,
            "range": "± 109238.83",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 11553628.7,
            "range": "± 154313.81",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 20577.95,
            "range": "± 340.76",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 42196.39,
            "range": "± 1277.99",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 29586.49,
            "range": "± 435.27",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4712.79,
            "range": "± 58.36",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 4681.5,
            "range": "± 122.48",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 4617.23,
            "range": "± 107.6",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "ffe785539187cdb8d450837f75f2d1383d5a5bc9",
          "message": "perf(ast)!: drop redundant ObjectProp.range, flatten CommentMap, and add byte-level AST fast path (#172)",
          "timestamp": "2026-12-27T14:55:43-05:00",
          "tree_id": "b8086385214004268d3a81eb5dfe69715ebe5831",
          "url": "https://github.com/dprint/jsonc-parser/commit/ffe785539187cdb8d450837f75f2d1383d5a5bc9"
        },
        "date": 1798401443106,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 9226712.4,
            "range": "± 80579.47",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 24049426.4,
            "range": "± 4438153.33",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 26351115.9,
            "range": "± 5167064.81",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 10952180.3,
            "range": "± 362828.2",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 4417490.7,
            "range": "± 38545.44",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 6782565.4,
            "range": "± 143850.93",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 9369.78,
            "range": "± 102.25",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 32607.19,
            "range": "± 321.2",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 14517.69,
            "range": "± 197.3",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 3415.56,
            "range": "± 78",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 3651.89,
            "range": "± 82.96",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 3551.65,
            "range": "± 58.14",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dsherret@users.noreply.github.com",
            "name": "David Sherret",
            "username": "dsherret"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "3d6e20b98dff52574c1ee3d313edab2c3afb84d3",
          "message": "perf(ast)!: replace Rc-backed CommentMap alias with flat sorted CommentMap struct (#173)",
          "timestamp": "2026-12-27T15:17:03-05:00",
          "tree_id": "02f26328570d81f93b7f8b67084f6065dc0d4fdf",
          "url": "https://github.com/dprint/jsonc-parser/commit/3d6e20b98dff52574c1ee3d313edab2c3afb84d3"
        },
        "date": 1798402727033,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 9045198.7,
            "range": "± 44826.64",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 22168364.3,
            "range": "± 2124288.39",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 23951751.2,
            "range": "± 2668856.8",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 11135852,
            "range": "± 185874.12",
            "unit": "ns/iter"
          },
          {
            "name": "comment_heavy_jsonc_ast_with_comments",
            "value": 201276.73,
            "range": "± 3200.21",
            "unit": "ns/iter"
          },
          {
            "name": "comment_heavy_jsonc_ast_with_comments_and_lookups",
            "value": 317356,
            "range": "± 4245.32",
            "unit": "ns/iter"
          },
          {
            "name": "comment_heavy_jsonc_comment_map_lookups",
            "value": 120653.16,
            "range": "± 5323.30",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 4364553.3,
            "range": "± 37011.68",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 6850090.7,
            "range": "± 92640.34",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 9642.01,
            "range": "± 112.63",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 33038.63,
            "range": "± 481.57",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 14502.82,
            "range": "± 140.15",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 3503.43,
            "range": "± 22.4",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast_with_comments",
            "value": 4140.26,
            "range": "± 53.01",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 3688.62,
            "range": "± 28.34",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 3649.4,
            "range": "± 35.5",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "committer": {
            "email": "dprintbot@users.noreply.github.com",
            "name": "dprintbot",
            "username": "dprintbot"
          },
          "distinct": true,
          "id": "ce221ecbb7e2d48bd060af5bf16abfa2fc12046f",
          "message": "0.35.0",
          "timestamp": "2026-12-27T20:53:12Z",
          "tree_id": "75fa3dd8c81c5ad779d417884bdbe75c46642a0b",
          "url": "https://github.com/dprint/jsonc-parser/commit/ce221ecbb7e2d48bd060af5bf16abfa2fc12046f"
        },
        "date": 1798404931285,
        "tool": "cargo",
        "benches": [
          {
            "name": "citm_catalog_json_large_ast",
            "value": 12257046.4,
            "range": "± 238222.24",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde",
            "value": 37041279.7,
            "range": "± 2738438.9",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_serde_value",
            "value": 38844796.6,
            "range": "± 1256628.33",
            "unit": "ns/iter"
          },
          {
            "name": "citm_catalog_json_large_value",
            "value": 15492802.3,
            "range": "± 955284.09",
            "unit": "ns/iter"
          },
          {
            "name": "comment_heavy_jsonc_ast_with_comments",
            "value": 270383.07,
            "range": "± 7840.7",
            "unit": "ns/iter"
          },
          {
            "name": "comment_heavy_jsonc_ast_with_comments_and_lookups",
            "value": 431785.52,
            "range": "± 12523.53",
            "unit": "ns/iter"
          },
          {
            "name": "comment_heavy_jsonc_comment_map_lookups",
            "value": 165216.39,
            "range": "± 4210.62",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_serde_struct",
            "value": 5650671.45,
            "range": "± 438393.43",
            "unit": "ns/iter"
          },
          {
            "name": "key_heavy_json_value",
            "value": 8621778.7,
            "range": "± 136487.56",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_ast",
            "value": 12258.79,
            "range": "± 211.61",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_serde_value",
            "value": 42681.24,
            "range": "± 1002.37",
            "unit": "ns/iter"
          },
          {
            "name": "package_json_value",
            "value": 18286.86,
            "range": "± 601.36",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast",
            "value": 4882.8,
            "range": "± 119.32",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_ast_with_comments",
            "value": 5595.45,
            "range": "± 133.73",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_serde_value",
            "value": 5178.61,
            "range": "± 106.32",
            "unit": "ns/iter"
          },
          {
            "name": "tsconfig_json_value",
            "value": 5063.08,
            "range": "± 236.04",
            "unit": "ns/iter"
          }
        ]
      }
    ]
  }
}